# Serena command execution and MCP diagnostics

## Asynchronous command policy

Serena's shell-command tool waits for the command to exit. A long-running build, package installation, test suite, migration, or diagnostic task can therefore outlive the MCP request timeout even when the child process is healthy.

For long-running work, use a detached background worker and poll it through separate short Serena calls. Never wait or poll in a loop inside one Serena call.

### Start a command

From the project root:

```powershell
.\scripts\diagnostics\start-background-command.ps1 `
  -Command "cargo check --workspace" `
  -WorkingDirectory "D:\@Project\ArttechPOS"
```

The script returns a Job ID, worker PID, and paths immediately. Job metadata and logs are stored outside the repository under:

```text
%USERPROFILE%\.serena\jobs\<JobId>\
```

### Poll status

Use a new short Serena call each time:

```powershell
.\scripts\diagnostics\get-background-command-status.ps1 -JobId "<JobId>"
```

Poll at sensible intervals (typically 2–5 seconds). Stop when the state is `completed`, `failed`, or `worker-exited-without-result`. The final status includes the process exit code, timestamps, duration, and log paths.

### Operational rules

- Keep quick, bounded, read-only commands synchronous.
- Use the background runner for builds, installs, tests, migrations, long scripts, and diagnostics.
- Never use `Start-Sleep` or an in-call polling loop in Serena.
- Treat MCP request timeout and the child job's deadline as separate limits.
- If a job is still running at the task deadline, report its Job ID and poll later; do not start a duplicate.
- Check the final exit code and output before reporting success.
- If the worker disappears without a final status, report an abnormal worker exit.
- Do not automatically kill jobs, restart Serena/tunnel-client, elevate privileges, or change database state as a timeout workaround.
- Jobs run under the current Windows user's permissions.
- Avoid secrets in command-line arguments and redact logs before sharing.

## MCP incident diagnostics

This workflow separates three failure domains:

1. ChatGPT host / MCP tunnel — local tunnel health, routing, dispatch, and response status.
2. Serena MCP process — server logs under `%USERPROFILE%\.serena\logs`.
3. Upstream ChatGPT host — failures before a request reaches the local tunnel; local logs cannot expose these.

After a Serena tool failure, run the read-only collector:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\diagnostics\collect-mcp-diagnostics.ps1 -Minutes 120
```

Bundles are written outside the repository to `%USERPROFILE%\.serena\diagnostics\yyyyMMdd-HHmmss\`.

### Failure classification

| Evidence | Likely failure domain | Action |
|---|---|---|
| health/readiness fails | Local tunnel-client process or runtime | Inspect health error and tunnel log; capture evidence before restarting |
| health passes, MCP route/probe/dispatch errors appear | Tunnel routing or Serena stdio startup/transport | Correlate route, request IDs, and Serena logs |
| command forwarded but no response arrives / timeout | MCP server stalled, stdio transport stalled, or host timeout | Check matching request ID and Serena process log; verify process state before retry |
| MCP response is HTTP 200 and has_error=false | Local tunnel and MCP dispatch worked for that request | If UI reports internal failure, suspect host/session or later response handling |
| Serena log is empty/missing while tunnel health passes | Insufficient server-side evidence | Record timestamp/tool/error and inspect process; an empty log is inconclusive |
| no matching request exists in tunnel log | Failure may have occurred before reaching local tunnel | Suspect upstream host/session; local logs cannot prove its internal cause |

### Incident handling

1. Record local timestamp with timezone, exact Serena tool name, visible error text, and project path.
2. Run the collector immediately after failure; tunnel-client logs are an in-memory buffer and may roll over.
3. Avoid repeatedly retrying the same failing tool call before evidence is captured.
4. Inspect host health, then tunnel logs for ERROR/WARN, timeout, failed, route, dispatcher, and request ID.
5. Inspect Serena process logs. A zero-byte log is inconclusive.
6. After evidence capture, retry one harmless read-only Serena operation to determine whether the session recovered.
7. Do not automatically restart Serena/tunnel-client, edit MCP configuration, or change application/database state during diagnosis.
8. Never copy credentials, .env contents, raw HTTP payloads, or unredacted secrets into a diagnostic bundle or issue report.

## Source

The incident collector was adapted from the working SyncUp diagnostics workflow. The asynchronous command runner is the ArttechPOS implementation of the global `global/serena-asynchronous-command-execution` policy.
