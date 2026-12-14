import { useState } from 'react'
import { deployNetwork } from './api'

type Props = { accessToken: string; canDeploy: boolean }

export function NetworkSettings({ accessToken, canDeploy }: Props) {
  const initialHost = window.location.hostname || 'pos.local'
  const [hostname, setHostname] = useState(/\.local$/i.test(initialHost) ? initialHost : 'pos.local')
  const [virtualIp, setVirtualIp] = useState(/^\d{1,3}(\.\d{1,3}){3}$/.test(initialHost) ? initialHost : '')
  const [port, setPort] = useState(window.location.port === '18080' ? '80' : (window.location.port || '80'))
  const [copied, setCopied] = useState(false)
  const [error, setError] = useState('')
  const [deploying, setDeploying] = useState(false)
  const [deployOutput, setDeployOutput] = useState('')
  const currentPort = window.location.port || (window.location.protocol === 'https:' ? '443' : '80')
  const normalizedHost = hostname.trim().toLowerCase()
  const validHost = /^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]*[a-z0-9])?)*\.local$/.test(normalizedHost)
  const ipParts = virtualIp.trim().split('.').map(Number)
  const validIp = ipParts.length === 4 && ipParts.every(part => Number.isInteger(part) && part >= 0 && part <= 255) && ipParts[0] >= 1 && ipParts[0] <= 223 && ipParts[3] >= 1 && ipParts[3] <= 254
  const numericPort = Number(port)
  const validPort = Number.isInteger(numericPort) && numericPort >= 1 && numericPort <= 65535
  const targetUrl = validHost && validIp && validPort
    ? 'http://' + normalizedHost + (numericPort === 80 ? '' : ':' + numericPort)
    : '—'
  const linuxCommand = 'sudo bash ./deploy/network/install-network-agent-linux.sh "$(pwd)" arttechpos'
  const th = document.documentElement.lang === 'th'
  const label = (thai: string, english: string) => th ? thai : english

  async function handleDeploy() {
    if (!canDeploy || !validPort || !validHost || !validIp || deploying) return
    const confirmed = window.confirm(label('ยืนยัน Deploy Network? ระบบจะเพิ่ม Virtual IP, ตั้งค่า Firewall และ mDNS พร้อมสร้างการเชื่อมต่อ Docker ใหม่', 'Deploy network settings? This adds the Virtual IP, configures Firewall and mDNS, and recreates the app container.'))
    if (!confirmed) return
    setDeploying(true)
    setError('')
    setDeployOutput('')
    try {
      const result = await deployNetwork(accessToken, { ip_address: virtualIp.trim(), hostname: normalizedHost, port: numericPort })
      setDeployOutput(result.output || result.message)
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : label('Deploy ไม่สำเร็จ', 'Deployment failed'))
    } finally {
      setDeploying(false)
    }
  }

  async function copy(value: string) {
    try {
      await navigator.clipboard.writeText(value)
      setCopied(true)
      setError('')
      window.setTimeout(() => setCopied(false), 2500)
    } catch {
      setError(label('ไม่สามารถคัดลอกได้ กรุณาคัดลอกคำสั่งด้วยตนเอง', 'Unable to copy. Please copy the command manually.'))
    }
  }

  return <section className="space-y-5">
    <header>
      <p className="text-xs font-semibold tracking-[0.16em] text-slate-400">ARTTECH POS · NETWORK</p>
      <h2 className="mt-1 text-2xl font-bold text-slate-950">{label('ตั้งค่า Network', 'Network settings')}</h2>
      <p className="mt-1 text-sm text-slate-500">{label('กำหนด Virtual IP และ mDNS เพื่อให้เครื่องใน LAN เข้าเว็บด้วยชื่อ .local โดยไม่ต้องตั้ง MikroTik DNS', 'Configure a Virtual IP and mDNS name so LAN devices can access this app using a .local hostname without MikroTik DNS.')}</p>
    </header>

    <div className="grid gap-3 sm:grid-cols-2">
      <article className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
        <p className="text-xs font-semibold uppercase tracking-wide text-slate-400">{label('URL ที่กำลังใช้งาน', 'Current URL')}</p>
        <p className="mt-2 break-all text-lg font-bold text-slate-900">{window.location.origin}</p>
        <p className="mt-1 text-xs text-slate-500">Host: {window.location.hostname} · Port: {currentPort}</p>
      </article>
      <article className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
        <p className="text-xs font-semibold uppercase tracking-wide text-slate-400">{label('URL หลังตั้งค่า', 'URL after setup')}</p>
        <p className="mt-2 break-all text-lg font-bold text-orange-600">{validHost && validIp && validPort ? <a href={targetUrl} target="_blank" rel="noreferrer" className="hover:underline">{targetUrl}</a> : targetUrl}</p>
        <p className="mt-1 text-xs text-slate-500">{label('ชื่อ .local จะถูกประกาศผ่าน mDNS จากเครื่อง Server', 'The .local hostname will be announced by the server through mDNS.')}</p>
      </article>
    </div>

    <div className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
      <h3 className="font-bold text-slate-900">{label('ค่าการเข้าถึง ArttechPOS', 'ArttechPOS access settings')}</h3>
      <div className="mt-4 grid gap-4 sm:grid-cols-2 xl:grid-cols-3">
        <label className="block text-sm font-medium text-slate-700">
          Project Virtual IP
          <input value={virtualIp} onChange={event => setVirtualIp(event.target.value)} inputMode="decimal" placeholder="192.168.1.21" className="mt-1.5 w-full rounded-lg border border-slate-300 px-3 py-2.5 text-sm outline-none focus:border-orange-400 focus:ring-4 focus:ring-orange-100" />
          <span className="mt-1 block text-xs font-normal text-slate-500">{label('IP เสมอบน LAN Adapter ของ Server ต้องอยู่ Subnet เดียวกันและไม่ซ้ำกับอุปกรณ์อื่น', 'Secondary IP on the server LAN adapter. It must be in the same subnet and unused.')}</span>
        </label>
        <label className="block text-sm font-medium text-slate-700">
          mDNS Hostname
          <input value={hostname} onChange={event => setHostname(event.target.value)} maxLength={253} placeholder="pos.local" className="mt-1.5 w-full rounded-lg border border-slate-300 px-3 py-2.5 text-sm outline-none focus:border-orange-400 focus:ring-4 focus:ring-orange-100" />
          <span className="mt-1 block text-xs font-normal text-slate-500">{label('ต้องลงท้ายด้วย .local เช่น pos.local เพื่อให้ระบบ mDNS ค้นหาชื่อได้', 'Must end with .local, for example pos.local, for mDNS discovery.')}</span>
        </label>
        <label className="block text-sm font-medium text-slate-700">
          Host Port
          <input type="number" min="1" max="65535" value={port} onChange={event => setPort(event.target.value)} className="mt-1.5 w-full rounded-lg border border-slate-300 px-3 py-2.5 text-sm outline-none focus:border-orange-400 focus:ring-4 focus:ring-orange-100" />
          <span className="mt-1 block text-xs font-normal text-slate-500">{label('ใช้ Port เดียวกับโปรเจกต์อื่นได้เมื่อ Virtual IP ต่างกัน', 'Can be reused by other projects when their Virtual IPs differ.')}</span>
        </label>
      </div>
      {error && <p role="alert" className="mt-3 text-sm text-rose-700">{error}</p>}

      <div className="mt-4 rounded-xl border border-sky-200 bg-sky-50 p-4 text-sm leading-6 text-sky-950">
        <p className="font-semibold">{label('ติดตั้ง Network Agent ครั้งแรก', 'Install the Network Agent once')}</p>
        <p className="mt-1">{label('บน Windows Server ให้เปิดโฟลเดอร์โปรเจกต์ แล้วดับเบิลคลิก deploy/network/Install-ArttechPOS-Network-Agent.cmd ตัวติดตั้งจะขอสิทธิ์ Administrator ติดตั้ง Python และ mDNS dependency สร้าง Agent อัตโนมัติ และเชื่อมต่อกับ Docker', 'On the Windows Server, run dist/ArttechPOS-Network-Agent-Setup.exe and select the existing project folder. The standalone installer requests Administrator permission, bundles the mDNS runtime, registers the Agent, and connects it to Docker.')}</p>
        <p className="mt-2 text-xs">{label('ต้องมี Docker ที่ทำงานอยู่และ Internet ในการติดตั้งครั้งแรก หาก Python ยังไม่มี ระบบจะติดตั้งผ่าน winget', 'Docker must already be running. The target Windows Server does not need Python installed.')}</p>
      </div>
      <div className="mt-4 flex flex-wrap items-center gap-3">
        <button type="button" onClick={() => void handleDeploy()} disabled={!canDeploy || !validPort || !validHost || !validIp || deploying} className="inline-flex items-center gap-2 rounded-lg bg-orange-600 px-5 py-3 text-sm font-semibold text-white hover:bg-orange-700 disabled:cursor-not-allowed disabled:opacity-40">
          {deploying ? <><span className="h-4 w-4 animate-spin rounded-full border-2 border-white border-t-transparent" />{label('กำลัง Deploy...', 'Deploying...')}</> : label('Deploy Network', 'Deploy Network')}
        </button>
        <span className="text-xs text-slate-500">{label('ต้องติดตั้ง Agent บนเครื่อง Server ก่อน', 'Install the Agent on the server first')}</span>
      </div>
      {!canDeploy && <p className="mt-2 text-xs text-rose-700">{label('บัญชีนี้ไม่มีสิทธิ์จัดการ Network', 'This account does not have network management permission.')}</p>}
      {deployOutput && <pre className="mt-3 max-h-56 overflow-auto whitespace-pre-wrap rounded-lg bg-slate-950 p-3 text-xs leading-5 text-emerald-200">{deployOutput}</pre>}
    </div>

    <div className="rounded-2xl border border-slate-200 bg-white p-5 shadow-sm">
      <h3 className="font-bold text-slate-900">{label('รองรับ Linux / Raspberry Pi 4 / Pi 5', 'Linux / Raspberry Pi 4 / Pi 5 support')}</h3>
      <p className="mt-2 text-sm leading-6 text-slate-600">{label('เมื่อติดตั้งบน Ubuntu / Debian / Raspberry Pi OS ที่ใช้ NetworkManager ให้รันคำสั่งนี้จากโฟลเดอร์โปรเจกต์ ระบบจะติดตั้ง Network Agent, systemd และ Avahi ให้พร้อมตั้งค่า Virtual IP และ mDNS', 'On Debian 12+, Ubuntu 22.04+, or Raspberry Pi OS Bookworm+ with NetworkManager active, run this command from the ArttechPOS project folder. It installs the Linux Network Agent, configures systemd and Avahi, creates the project token, and reconnects the app container.')}</p>
      <pre className="mt-3 overflow-x-auto rounded-lg bg-slate-950 p-3 text-xs leading-5 text-slate-100"><code>{linuxCommand}</code></pre>
      <button type="button" onClick={() => void copy(linuxCommand)} className="mt-3 rounded-lg border border-slate-300 px-4 py-2.5 text-sm font-semibold text-slate-700 hover:bg-slate-50 disabled:cursor-not-allowed disabled:opacity-40">
        {copied ? label('คัดลอกแล้ว', 'Copied') : label('คัดลอกคำสั่ง Raspberry Pi', 'Install Linux Network Agent')}
      </button>
      <p className="mt-3 text-xs leading-5 text-slate-500">{label('หมายเหตุ: mDNS ใช้งานผ่าน Multicast ภายในเครือข่ายเดียวกัน อุปกรณ์ลูกข่ายต้องรองรับ mDNS และเครือข่ายต้องไม่ปิดกั้น Multicast UDP 5353', 'Note: Linux installer requires Docker Compose v2 and an active NetworkManager connection. mDNS uses multicast UDP 5353, so client devices and the LAN must support multicast.')}</p>
    </div>
  </section>
}
