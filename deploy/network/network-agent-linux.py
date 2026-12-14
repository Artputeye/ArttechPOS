#!/usr/bin/env python3
"""Small standard-library HTTP agent for ArttechPOS Linux hosts."""
import ipaddress
import json
import logging
import os
import re
import subprocess
from threading import Lock
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

CONFIG_PATH = Path("/etc/arttechpos/network-agent.json")
LOG_PATH = Path(os.environ.get("ARTTECHPOS_AGENT_LOG", "/var/log/arttechpos-network-agent.log"))
LOG_PATH.parent.mkdir(parents=True, exist_ok=True)
BIND_HOST = os.environ.get("NETWORK_AGENT_BIND", "0.0.0.0")
PORT = 8765
MAX_BODY = 4096
PROJECT_ID_RE = re.compile(r"^[a-z0-9][a-z0-9-]{0,31}$")
HOST_LABEL_RE = re.compile(r"^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?$")
DEPLOY_LOCK = Lock()

logging.basicConfig(
    level=logging.INFO,
    format="%(asctime)s %(levelname)s %(message)s",
    handlers=[logging.FileHandler(LOG_PATH), logging.StreamHandler()],
)
log = logging.getLogger("arttechpos-network-agent")


def load_config():
    with CONFIG_PATH.open("r", encoding="utf-8") as handle:
        data = json.load(handle)
    if not isinstance(data.get("projects"), dict):
        raise RuntimeError("Agent project registry is invalid")
    return data


def valid_payload(payload):
    try:
        ip = ipaddress.IPv4Address(payload["ip_address"])
        port = int(payload["port"])
        hostname = str(payload["hostname"]).lower()
    except (KeyError, ValueError, TypeError):
        return False
    if ip.is_unspecified or ip.is_multicast or ip.is_loopback or ip.is_reserved:
        return False
    if not 1 <= port <= 65535 or len(hostname) > 253 or not hostname.endswith(".local"):
        return False
    return all(1 <= len(label) <= 63 and HOST_LABEL_RE.fullmatch(label)
               for label in hostname.split("."))


def source_allowed(client_ip, project):
    try:
        address = ipaddress.ip_address(client_ip)
        networks = [ipaddress.ip_network(item) for item in project.get("allowed_networks", [])]
        return address.is_loopback or any(address in network for network in networks)
    except ValueError:
        return False


class Handler(BaseHTTPRequestHandler):
    server_version = "ArttechPOSNetworkAgent/1.0"

    def send_json(self, status, body):
        encoded = json.dumps(body, separators=(",", ":")).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(encoded)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(encoded)

    def do_GET(self):
        if self.path == "/health":
            self.send_json(200, {"success": True, "message": "Network Agent is running", "output": None})
        else:
            self.send_json(404, {"success": False, "message": "Not found", "output": None})

    def do_POST(self):
        if self.path != "/deploy":
            self.send_json(404, {"success": False, "message": "Not found", "output": None})
            return
        try:
            length = int(self.headers.get("Content-Length", "0"))
        except ValueError:
            length = 0
        if length <= 0 or length > MAX_BODY:
            self.send_json(413, {"success": False, "message": "Invalid request size", "output": None})
            return
        try:
            payload = json.loads(self.rfile.read(length).decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError):
            self.send_json(400, {"success": False, "message": "Invalid JSON", "output": None})
            return
        if not isinstance(payload, dict):
            self.send_json(400, {"success": False, "message": "Invalid JSON object", "output": None})
            return
        project_id = str(payload.get("project_id", ""))
        if not PROJECT_ID_RE.fullmatch(project_id):
            self.send_json(400, {"success": False, "message": "Invalid project identifier", "output": None})
            return
        try:
            project = load_config()["projects"].get(project_id)
        except Exception:
            log.exception("Unable to read project registry")
            self.send_json(503, {"success": False, "message": "Agent configuration unavailable", "output": None})
            return
        if not project:
            self.send_json(404, {"success": False, "message": "Project is not registered with this Network Agent", "output": None})
            return
        if not source_allowed(self.client_address[0], project):
            self.send_json(403, {"success": False, "message": "Request source is not an approved Docker network", "output": None})
            return
        authorization = self.headers.get("Authorization", "")
        presented = authorization[7:] if authorization.startswith("Bearer ") else ""
        expected = str(project.get("token", ""))
        import hmac
        if not expected or not hmac.compare_digest(presented, expected):
            self.send_json(401, {"success": False, "message": "Unauthorized", "output": None})
            return
        if not isinstance(payload, dict) or not valid_payload(payload):
            self.send_json(400, {"success": False, "message": "Invalid deployment settings", "output": None})
            return
        project_root = Path(str(project.get("project_root", ""))).resolve()
        script = project_root / "deploy" / "network" / "apply-virtual-ip-linux.sh"
        if not script.is_file():
            self.send_json(503, {"success": False, "message": "Linux deployment script was not found", "output": None})
            return
        command = ["/bin/bash", str(script), str(payload["ip_address"]), str(payload["hostname"]).lower(),
                   str(int(payload["port"])), project_id]
        try:
            with DEPLOY_LOCK:
                completed = subprocess.run(command, cwd=str(project_root), text=True, capture_output=True,
                                           timeout=210, check=False)
            output = (completed.stdout + "\n" + completed.stderr).strip()[-12000:]
            if completed.returncode == 0:
                log.info("Deployment succeeded for %s: %s / %s", project_id, payload["ip_address"], payload["hostname"])
                self.send_json(200, {"success": True, "message": "Network settings deployed successfully", "output": output})
            else:
                log.error("Deployment failed for %s (exit %s): %s", project_id, completed.returncode, output)
                self.send_json(500, {"success": False, "message": "Deployment failed (exit code %s)" % completed.returncode, "output": output})
        except subprocess.TimeoutExpired:
            self.send_json(504, {"success": False, "message": "Network deployment timed out", "output": None})
        except Exception:
            log.exception("Deployment request failed")
            self.send_json(500, {"success": False, "message": "Network Agent request failed", "output": None})

    def log_message(self, fmt, *args):
        log.info("%s - %s", self.client_address[0], fmt % args)


if __name__ == "__main__":
    server = ThreadingHTTPServer((BIND_HOST, PORT), Handler)
    server.daemon_threads = True
    log.info("Network Agent listening on %s:%s", BIND_HOST, PORT)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
