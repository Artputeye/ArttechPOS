import json, logging, signal, time, ipaddress
from pathlib import Path
import sys
sys.path.insert(0, r"C:\ProgramData\ArttechPOS\python-libs")
from zeroconf import ServiceInfo, Zeroconf

CONFIG = Path(r"C:\ProgramData\ArttechPOS\mdns.json")
logging.basicConfig(filename=r"C:\ProgramData\ArttechPOS\mdns.log", level=logging.INFO, format="%(asctime)s %(levelname)s %(message)s")

def main():
    config = json.loads(CONFIG.read_text(encoding="utf-8"))
    records = config.get("records", [])
    if not records:
        raise RuntimeError("No mDNS records configured")
    responders, services = [], []
    for record in records:
        domain = record["domain"].rstrip(".").lower()
        ip = record["ip"]
        port = int(record.get("port", 8080))
        responder = Zeroconf(interfaces=[ip])
        name = "ArttechPOS-" + domain.replace(".", "-") + "._http._tcp.local."
        info = ServiceInfo("_http._tcp.local.", name, addresses=[ipaddress.IPv4Address(ip).packed], port=port, properties={"path": "/", "project": "ArttechPOS"}, server=domain + ".")
        responder.register_service(info)
        responders.append(responder)
        services.append(info)
        logging.info("Registered %s -> %s:%s", domain, ip, port)
    running = True
    def stop(_signum, _frame):
        nonlocal running
        running = False
    signal.signal(signal.SIGINT, stop)
    signal.signal(signal.SIGTERM, stop)
    try:
        while running: time.sleep(1)
    finally:
        for responder, info in zip(responders, services):
            responder.unregister_service(info)
            responder.close()

if __name__ == "__main__": main()