// Windows integration regression: polling must work while stdin stays open and idle.
const { test } = require('node:test');
const assert = require('node:assert/strict');
const { spawn } = require('node:child_process');
const path = require('node:path');

// Starting PowerShell, loading the Windows media libraries and compiling the stdin helper usually takes
// 3-5 s, but on a busy GitHub runner it has passed 10 s. The limit is generous so only a real stall fails.
const STALL_MS = 30000;

test('media worker emits repeated frames without receiving a command', { skip: process.platform !== 'win32', timeout: STALL_MS + 15000 }, async () => {
  const started = Date.now();
  // The same switches the plugin uses (media-session.js): a fresh Windows only allows scripts with Bypass.
  const child = spawn('powershell.exe', ['-NoLogo', '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File',
    path.join(__dirname, '../com.minimalhandle.sleekmeeter.sdPlugin/bin/media-session.ps1')],
    { windowsHide: true, stdio: ['pipe', 'pipe', 'pipe'] });
  let buffer = '';
  let frames = 0;
  let firstFrameMs = null;
  let stderr = '';
  // Enough to tell a slow start (no frames yet) from a loop that stopped (some frames, then none).
  const details = () => `${frames} of 3 frames after ${Date.now() - started} ms` +
    (firstFrameMs === null ? ', none yet' : `, first after ${firstFrameMs} ms`) +
    (stderr.trim() ? `\nPowerShell said:\n${stderr.trim().slice(-2000)}` : '');
  try {
    await new Promise((resolve, reject) => {
      const timeout = setTimeout(() => reject(new Error(`Media polling stalled with idle stdin: ${details()}`)), STALL_MS);
      child.once('error', error => { clearTimeout(timeout); reject(error); });
      child.once('exit', code => { if (frames < 3) { clearTimeout(timeout); reject(new Error(`Worker exited early with code ${code}: ${details()}`)); } });
      child.stderr.on('data', chunk => { stderr = (stderr + chunk).slice(-4000); });
      child.stdout.on('data', chunk => {
        buffer += chunk;
        let newline;
        while ((newline = buffer.indexOf('\n')) >= 0) {
          const line = buffer.slice(0, newline);
          buffer = buffer.slice(newline + 1);
          try {
            const frame = JSON.parse(line);
            assert.equal(typeof frame.players.spotify.available, 'boolean');
            assert.equal(typeof frame.players.auto.available, 'boolean');
            if (firstFrameMs === null) firstFrameMs = Date.now() - started;
            if (++frames >= 3) { clearTimeout(timeout); resolve(); }
          } catch (error) { clearTimeout(timeout); reject(error); }
        }
      });
    });
  } finally {
    child.stdin.end();
    const kill = setTimeout(() => child.kill(), 1500);
    await new Promise(resolve => child.exitCode !== null ? resolve() : child.once('exit', resolve));
    clearTimeout(kill);
  }
});
