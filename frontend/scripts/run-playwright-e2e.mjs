import { spawn } from 'node:child_process'
import { mkdir, readFile, writeFile } from 'node:fs/promises'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'

const scriptDir = dirname(fileURLToPath(import.meta.url))
const root = join(scriptDir, '..')
const resultsDir = join(root, 'test-results')
await mkdir(resultsDir, { recursive: true })

const stdoutPath = join(resultsDir, 'e2e-stdout.log')
const stderrPath = join(resultsDir, 'e2e-stderr.log')
const cliPath = join(root, 'node_modules', '@playwright', 'test', 'cli.js')
const child = spawn(process.execPath, [cliPath, 'test'], {
  cwd: root,
  env: process.env,
  stdio: ['ignore', 'pipe', 'pipe'],
})

const stdoutChunks = []
const stderrChunks = []
child.stdout.on('data', (chunk) => stdoutChunks.push(chunk))
child.stderr.on('data', (chunk) => stderrChunks.push(chunk))
const exitCode = await new Promise((resolve, reject) => {
  child.once('error', reject)
  child.once('close', (code) => resolve(code ?? 1))
})

const stdout = Buffer.concat(stdoutChunks).toString('utf8')
const stderr = Buffer.concat(stderrChunks).toString('utf8')
await Promise.all([
  writeFile(stdoutPath, stdout),
  writeFile(stderrPath, stderr),
])

const reportPath = join(resultsDir, 'e2e-results.json')
try {
  const report = JSON.parse(await readFile(reportPath, 'utf8'))
  const stats = report.stats ?? {}
  const passed = Number(stats.expected ?? 0)
  const failed = Number(stats.unexpected ?? 0)
  const flaky = Number(stats.flaky ?? 0)
  const skipped = Number(stats.skipped ?? 0)
  const total = passed + failed + flaky + skipped
  const durationSeconds = (Number(stats.duration ?? 0) / 1000).toFixed(1)

  console.log(`Playwright E2E: total=${total}, passed=${passed}, failed=${failed}, flaky=${flaky}, skipped=${skipped}, duration=${durationSeconds}s, exitCode=${exitCode}`)

  const failures = []
  const visit = (suites = []) => {
    for (const suite of suites) {
      for (const spec of suite.specs ?? []) {
        for (const test of spec.tests ?? []) {
          for (const result of test.results ?? []) {
            if (result.status === 'failed' || result.status === 'timedOut') {
              failures.push({ title: spec.title, error: result.error?.message ?? result.errors?.[0]?.message ?? 'No error details' })
            }
          }
        }
      }
      visit(suite.suites)
    }
  }
  visit(report.suites)
  for (const failure of failures.slice(0, 5)) {
    console.log(`FAIL: ${failure.title} — ${String(failure.error).split('\n')[0].slice(0, 240)}`)
  }
  console.log(`Full reports and artifacts: ${resultsDir}`)
} catch {
  console.log(`Playwright process exited with code ${exitCode}; JSON report was not available.`)
  console.log(`stdout: ${stdoutPath}`)
  console.log(`stderr: ${stderrPath}`)
  if (stderr.trim()) console.log(stderr.trim().slice(-1200))
  else if (stdout.trim()) console.log(stdout.trim().slice(-1200))
}

process.exitCode = Number(exitCode)
