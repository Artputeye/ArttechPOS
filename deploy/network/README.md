# ArttechPOS Network Agent (Windows and Linux)

Linux / Raspberry Pi OS installation: see [README-LINUX.md](README-LINUX.md).

The shared Windows Network Agent lets a Manager deploy a project's Windows host Virtual IP, TCP firewall rule, Docker host binding, and mDNS hostname from **Settings → Network**. One Agent can register multiple independent projects on the same Windows host; each project has its own project ID and private token, while mDNS publishes all registered hostnames. The ArttechPOS installer registers the `arttechpos` project ID.

## One-time installation

1. Deploy ArttechPOS on the Windows Server and ensure Docker Engine is running.
2. Ensure `deploy/docker/production.env` exists and is configured for this server. Do not copy another server's secrets.
3. Run `deploy/network/build-network-agent-installer.ps1` on the build machine to create `dist/ArttechPOS-Network-Agent-Setup.exe` (requires Python 3.14, PyInstaller, the pinned Zeroconf dependency, and the .NET Framework C# compiler).
4. Copy the EXE to the Windows Server and double-click it. Enter the existing ArttechPOS project folder when prompted, then approve the Windows Administrator prompt.
5. The self-extracting installer bundles the mDNS runtime; the target server does not need Python or Internet access for Python packages. It registers the Network Agent and mDNS responder as SYSTEM startup tasks, creates a private bearer token, updates that project's app environment, and recreates only its app container.
6. Open **Settings → Network**, enter an unused IPv4 address in the server LAN subnet, a hostname ending in `.local`, and a host port. Exclude the address from the DHCP pool first.
7. Select **Deploy Network** and confirm. The app calls the local Windows Agent; the Agent invokes the fixed ArttechPOS deployment script. It does not accept arbitrary shell commands. The app-container restart is queued a few seconds after the API response so the browser can receive the deployment result before its connection is interrupted.

## Requirements

- Supported Windows Server / Windows 10 or 11 host with PowerShell 5.1 and Windows networking cmdlets.
- Docker Engine and Docker Compose v2 already installed and running.
- Administrator access for installation and network changes.
- Build machine only: Python 3.14 with Internet access for PyInstaller and the pinned Zeroconf build dependency, plus the .NET Framework C# compiler (`csc.exe`). The target server does not need Python or package downloads.
- Docker must support the `host-gateway` extra-host entry.

The installer is for the Network Agent on a machine where ArttechPOS is already deployed. It is not a complete ArttechPOS application installer; database secrets, initial application setup, and Docker deployment remain separate.

## Security

- The Agent listens on TCP 8765 and requires a random 256-bit bearer token.
- Each project's token is stored in that app's private environment and in the shared Agent's ACL-restricted ProgramData project registry. Installing another project merges its registration rather than replacing existing projects.
- The Windows Firewall rule is limited to local/private network address ranges. The Agent accepts only health checks and the fixed `POST /deploy` operation.
- The backend independently requires an authenticated Manager account.
- The Agent runs as LocalSystem so it can change the host IP and firewall. Review the scripts before installing on a production host.

## Logs and maintenance

- Agent log: `C:\ProgramData\ArttechPOS\network-agent.log`
- mDNS log: `C:\ProgramData\ArttechPOS\mdns.log`
- Scheduled tasks: `ArttechPOS-Network-Agent` and `ArttechPOS-mDNS`

Re-run the installer after updating the Agent scripts. It rotates the bearer token and recreates the app container. Do not manually publish TCP 8765 to the Internet.
