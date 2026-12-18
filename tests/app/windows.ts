// Helpers for the real-app tests on Windows: start the built app with its
// own WebView2 data folder, read its windows, close them, and list
// processes. Windows APIs are reached through PowerShell, passed as an
// encoded command so that the script policy does not apply.

import { spawn, spawnSync, type ChildProcess } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { parse } from 'smol-toml';

export const root = join(import.meta.dirname, '..', '..');

// Where Cargo puts the builds: target/ unless CARGO_TARGET_DIR or a Cargo
// config moves it, so a test never runs a stale executable left elsewhere.
export const targetDir: string = (() => {
  const result = spawnSync('cargo', ['metadata', '--format-version', '1', '--no-deps', '--offline'], {
    cwd: root,
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.status !== 0) throw new Error(`cargo metadata failed: ${result.error?.message ?? result.stderr}`);
  return JSON.parse(result.stdout).target_directory;
})();
export const releaseExe = join(targetDir, 'release', 'mediapp.exe');
export const debugExe = join(targetDir, 'debug', 'mediapp.exe');
export const isWindows = process.platform === 'win32';

/** Removes a folder and all it holds, trying for up to 15 seconds: Windows
 * keeps files of a program that has just ended in use for a moment. The
 * retries of rmSync itself do not cover a refusal of the folder. */
export function removeFolder(folder: string): void {
  const deadline = Date.now() + 15_000;
  for (;;) {
    try {
      rmSync(folder, { recursive: true, force: true });
      return;
    } catch (error) {
      if (Date.now() > deadline) throw error;
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 250);
    }
  }
}

// The version in the root Cargo.toml, the project's single version source.
export function workspaceVersion(): string {
  const manifest = parse(readFileSync(join(root, 'Cargo.toml'), 'utf8')) as {
    workspace: { package: { version: string } };
  };
  return manifest.workspace.package.version;
}

const WINDOWS_TYPE = `
Add-Type -TypeDefinition @"
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
public static class MediappTestWindows {
  delegate bool EnumProc(IntPtr hwnd, IntPtr data);
  [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc callback, IntPtr data);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int size);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd, StringBuilder text, int size);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr hwnd, uint message, IntPtr w, IntPtr l);
  [StructLayout(LayoutKind.Sequential)] struct Rect { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out Rect rect);
  [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr hwnd, int index);
  const int GWL_EXSTYLE = -20;
  const int WS_EX_TOOLWINDOW = 0x80;
  // The top-level windows of the process that a person can see: visible,
  // with an area, and not tool windows, the rule the taskbar and Alt-Tab
  // follow. This leaves out the windowing library's own "Tao Thread Event
  // Target", a transparent 16 by 16 tool window. Each is given as "title" or,
  // when withClass is set, "class|title".
  public static List<KeyValuePair<IntPtr, string>> Visible(uint pid, bool withClass = false) {
    var found = new List<KeyValuePair<IntPtr, string>>();
    EnumWindows((hwnd, data) => {
      uint owner;
      Rect rect;
      GetWindowThreadProcessId(hwnd, out owner);
      if (owner == pid && IsWindowVisible(hwnd) && GetWindowRect(hwnd, out rect)
          && rect.Right > rect.Left && rect.Bottom > rect.Top
          && (GetWindowLong(hwnd, GWL_EXSTYLE) & WS_EX_TOOLWINDOW) == 0) {
        var text = new StringBuilder(512);
        GetWindowText(hwnd, text, text.Capacity);
        var name = new StringBuilder(256);
        GetClassName(hwnd, name, name.Capacity);
        found.Add(new KeyValuePair<IntPtr, string>(hwnd, withClass ? name + "|" + text : text.ToString()));
      }
      return true;
    }, IntPtr.Zero);
    return found;
  }
  [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
  [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr hwnd);
  [DllImport("user32.dll")] static extern bool IsIconic(IntPtr hwnd);
  [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr hwnd, int command);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int cx, int cy, uint flags);
  // Real pixels on every screen, whatever its scaling: without this,
  // Windows gives a PowerShell process scaled coordinates.
  public static void Aware() { SetThreadDpiAwarenessContext(new IntPtr(-4)); }
  // "left,top,right,bottom,maximised,minimised" of the first visible window.
  public static string Place(uint pid) {
    Aware();
    foreach (var window in Visible(pid)) {
      Rect rect;
      GetWindowRect(window.Key, out rect);
      return rect.Left + "," + rect.Top + "," + rect.Right + "," + rect.Bottom + "," + IsZoomed(window.Key) + "," + IsIconic(window.Key);
    }
    return "";
  }
  public static void Move(uint pid, int x, int y, int width, int height) {
    Aware();
    foreach (var window in Visible(pid)) SetWindowPos(window.Key, IntPtr.Zero, x, y, width, height, 0x0014);
  }
  // 3 maximises, 6 minimises, 9 restores.
  public static void Show(uint pid, int command) {
    Aware();
    foreach (var window in Visible(pid)) ShowWindow(window.Key, command);
  }
  [DllImport("user32.dll")] static extern bool SystemParametersInfo(uint action, uint param, out Rect rect, uint winIni);
  // "left,top,right,bottom" of the main screen's usable area, in real pixels.
  public static string WorkArea() {
    Aware();
    Rect rect;
    SystemParametersInfo(0x30, 0, out rect, 0);
    return rect.Left + "," + rect.Top + "," + rect.Right + "," + rect.Bottom;
  }
  public static int Close(uint pid) {
    var windows = Visible(pid);
    foreach (var window in windows) PostMessage(window.Key, 0x0010, IntPtr.Zero, IntPtr.Zero);
    return windows.Count;
  }
}
"@
`;

// Runs a Windows PowerShell script and returns what it printed. Output is
// UTF-8: in the console's own code page some characters (such as a bullet)
// would become control characters, which break the JSON the scripts print.
// Progress records are silenced, since they would arrive on stderr.
function powershell(script: string, timeoutMs: number): string {
  const full = `[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)\n$ProgressPreference = 'SilentlyContinue'\n${script}`;
  const result = spawnSync(
    'powershell.exe',
    ['-NoProfile', '-NonInteractive', '-EncodedCommand', Buffer.from(full, 'utf16le').toString('base64')],
    { encoding: 'utf8', timeout: timeoutMs, maxBuffer: 64 * 1024 * 1024 },
  );
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(`PowerShell failed: ${result.stderr}`);
  return result.stdout.trim();
}

export interface WindowsSeen {
  // The visible top-level windows of the process when the wait ended.
  titles: string[];
  // Whether a window with the expected title appeared before the deadline.
  matched: boolean;
  // Whether the process had already exited.
  exited: boolean;
  elapsedMs: number;
}

// Waits until a visible top-level window of the process has exactly the
// given title, or the deadline passes, or the process exits. The whole wait
// runs in one PowerShell process.
export function waitForTitle(pid: number, title: string, timeoutMs: number): WindowsSeen {
  const script = `${WINDOWS_TYPE}
$expected = '${title.replace(/'/g, "''")}'
$watch = [Diagnostics.Stopwatch]::StartNew()
$titles = @(); $matched = $false; $exited = $false
while ($watch.ElapsedMilliseconds -lt ${timeoutMs}) {
  if (-not (Get-Process -Id ${pid} -ErrorAction SilentlyContinue)) { $exited = $true; break }
  $titles = @([MediappTestWindows]::Visible(${pid}) | ForEach-Object { $_.Value })
  if ($titles -contains $expected) { $matched = $true; break }
  Start-Sleep -Milliseconds 200
}
ConvertTo-Json -Compress @{ titles = $titles; matched = $matched; exited = $exited; elapsedMs = $watch.ElapsedMilliseconds }
`;
  const seen = JSON.parse(powershell(script, timeoutMs + 30_000));
  return { ...seen, titles: [seen.titles ?? []].flat() };
}

export type WindowPlaceSeen = {
  left: number;
  top: number;
  width: number;
  height: number;
  maximized: boolean;
  minimized: boolean;
};

/** The outer rectangle and state of the process's visible window, in real pixels. */
export function windowPlace(pid: number): WindowPlaceSeen | null {
  const text = powershell(`${WINDOWS_TYPE}\n[MediappTestWindows]::Place(${pid})`, 60_000);
  if (!text) return null;
  const [left, top, right, bottom, maximized, minimized] = text.split(',');
  return {
    left: Number(left),
    top: Number(top),
    width: Number(right) - Number(left),
    height: Number(bottom) - Number(top),
    maximized: maximized === 'True',
    minimized: minimized === 'True',
  };
}

type Area = { left: number; top: number; width: number; height: number };

// The screen the tests open their windows on: the usable area of a screen
// that is not the main one, so that a person working on the main screen is
// never interrupted. Null when there is only one screen (CI runners), or
// when MEDIAPP_TEST_SCREEN=main asks for the main screen.
export const testScreen: Area | null = (() => {
  if (!isWindows || process.env.MEDIAPP_TEST_SCREEN === 'main') return null;
  const lines = powershell(
    `${WINDOWS_TYPE}\n[MediappTestWindows]::WorkArea() | Out-Null\nAdd-Type -AssemblyName System.Windows.Forms\n[System.Windows.Forms.Screen]::AllScreens | Where-Object { -not $_.Primary } | ForEach-Object { $a = $_.WorkingArea; '{0},{1},{2},{3}' -f $a.Left, $a.Top, $a.Width, $a.Height }`,
    60_000,
  )
    .trim()
    .split(/\r?\n/)
    .filter(Boolean);
  if (lines.length === 0) return null;
  const [left, top, width, height] = lines[0].split(',').map(Number);
  return { left, top, width, height };
})();

// The window place an app started by a test opens at, inside the test
// screen: the app reads it from its settings and places its hidden window
// there before showing it, so no window ever appears on the main screen.
function testPlace(screen: Area) {
  return {
    x: screen.left + 40,
    y: screen.top + 30,
    width: Math.min(1100, screen.width - 100),
    height: Math.min(760, screen.height - 80),
    maximized: false,
  };
}

// Adds the test screen's place to the settings in the folder, unless they
// already keep a window place. A damaged file is left as it is (the app
// then opens on the main screen, so a test that needs one skips itself
// while a test screen is in use).
function placeOnTestScreen(folder: string) {
  if (!testScreen) return;
  const file = join(folder, 'settings.json');
  let settings: Record<string, unknown> = {};
  if (existsSync(file)) {
    try {
      const parsed = JSON.parse(readFileSync(file, 'utf8'));
      if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return;
      settings = parsed;
    } catch {
      return;
    }
  }
  if (settings.window) return;
  mkdirSync(folder, { recursive: true });
  writeFileSync(file, JSON.stringify({ ...settings, window: testPlace(testScreen) }));
}

/** The usable area of the screen the tests use, in real pixels: the test
 * screen if there is one, otherwise the main screen. */
export function workArea(): Area {
  if (testScreen) return testScreen;
  const [left, top, right, bottom] = powershell(`${WINDOWS_TYPE}\n[MediappTestWindows]::WorkArea()`, 60_000)
    .trim()
    .split(',')
    .map(Number);
  return { left, top, width: right - left, height: bottom - top };
}

/** Moves and resizes the visible window, in real pixels, as a person would. */
export function moveWindow(pid: number, x: number, y: number, width: number, height: number): void {
  powershell(`${WINDOWS_TYPE}\n[MediappTestWindows]::Move(${pid}, ${x}, ${y}, ${width}, ${height})`, 60_000);
}

/** Maximises, minimises or restores the visible window. */
export function showWindow(pid: number, how: 'maximize' | 'minimize' | 'restore'): void {
  const command = { maximize: 3, minimize: 6, restore: 9 }[how];
  powershell(`${WINDOWS_TYPE}\n[MediappTestWindows]::Show(${pid}, ${command})`, 60_000);
}

// Watches the process until a visible window has the given title, and
// returns every set of visible titles seen on the way: a window shown
// before its page was drawn would appear here with another title.
export function titlesUntil(pid: number, title: string, timeoutMs: number): { seen: string[]; matched: boolean } {
  const script = `${WINDOWS_TYPE}
$expected = '${title.replace(/'/g, "''")}'
$watch = [Diagnostics.Stopwatch]::StartNew()
$seen = New-Object System.Collections.Generic.HashSet[string]
$matched = $false
while ($watch.ElapsedMilliseconds -lt ${timeoutMs}) {
  if (-not (Get-Process -Id ${pid} -ErrorAction SilentlyContinue)) { break }
  $titles = @([MediappTestWindows]::Visible(${pid}) | ForEach-Object { $_.Value })
  [void]$seen.Add(($titles -join ' | '))
  if ($titles -contains $expected) { $matched = $true; break }
  Start-Sleep -Milliseconds 10
}
ConvertTo-Json -Compress @{ seen = @($seen); matched = $matched }
`;
  const result = JSON.parse(powershell(script, timeoutMs + 30_000));
  return { seen: [result.seen ?? []].flat(), matched: result.matched };
}

// Asks every visible top-level window of the process to close, as the
// close button does (WM_CLOSE). Returns how many windows were asked.
export function closeWindows(pid: number): number {
  return Number(powershell(`${WINDOWS_TYPE}\n[MediappTestWindows]::Close(${pid})`, 60_000));
}

export interface ProcessInfo {
  pid: number;
  parent: number;
  name: string;
  path: string;
  commandLine: string;
  created: string;
}

// Every process on the machine, with its parent and command line. Windows
// PowerShell 5.1 writes some control characters into JSON strings unescaped,
// so they are replaced by spaces first.
export function listProcesses(): ProcessInfo[] {
  const script = `
function Clean([string]$text) { $text -replace '[\\x00-\\x1f]', ' ' }
$list = Get-CimInstance Win32_Process | ForEach-Object {
  @{ pid = [int]$_.ProcessId; parent = [int]$_.ParentProcessId; name = (Clean $_.Name);
     path = (Clean $_.ExecutablePath); commandLine = (Clean $_.CommandLine);
     created = [string]$_.CreationDate.ToString('o') }
}
ConvertTo-Json -Compress -Depth 3 @($list)
`;
  return JSON.parse(powershell(script, 60_000));
}

// The process and everything it started, directly or not, that is running.
export function descendants(pid: number, processes = listProcesses()): ProcessInfo[] {
  const found = processes.filter((process) => process.pid === pid);
  for (let index = 0; index < found.length; index += 1) {
    for (const process of processes) {
      if (process.parent === found[index].pid && !found.includes(process) && process.created >= found[index].created) {
        found.push(process);
      }
    }
  }
  return found;
}

// Ends a process and everything it started.
export function killTree(pid: number) {
  spawnSync('taskkill.exe', ['/PID', String(pid), '/T', '/F'], { encoding: 'utf8' });
}

// Waits until no process matches, polling every 250 ms. Returns those still
// running at the deadline.
export async function waitUntilGone(matches: (process: ProcessInfo) => boolean, timeoutMs: number) {
  const deadline = Date.now() + timeoutMs;
  for (;;) {
    const left = listProcesses().filter(matches);
    if (left.length === 0 || Date.now() > deadline) return left;
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
}

export interface StartedApp {
  child: ChildProcess;
  dataFolder: string;
  exited: Promise<number | null>;
  // Ends whatever is left and removes the data folder, unless the caller
  // gave the folder.
  cleanUp(): void;
}

/** Where an app started with this data folder keeps its settings. */
export function settingsFolder(dataFolder: string): string {
  return join(dataFolder, 'mediapp-settings');
}

// Starts a program with its own WebView2 data folder, so that its helper
// processes can be found by that folder's path and nothing is shared with
// another copy of the app. A folder can be given, to start the app again
// with the same data, as a person does.
export function startWithOwnData(
  command: string,
  args: string[],
  options: { cwd?: string; shell?: boolean; dataFolder?: string; env?: Record<string, string> } = {},
): StartedApp {
  const dataFolder = options.dataFolder ?? mkdtempSync(join(tmpdir(), 'mediapp-webview-'));
  placeOnTestScreen(options.env?.MEDIAPP_CONFIG_DIR ?? settingsFolder(dataFolder));
  const child = spawn(command, args, {
    cwd: options.cwd ?? root,
    shell: options.shell ?? false,
    // The app keeps its choices inside the same folder, never in the
    // owner's own (plan 002, "Data model"). Starting again with the same
    // folder finds the choices a person would.
    env: {
      ...process.env,
      WEBVIEW2_USER_DATA_FOLDER: dataFolder,
      MEDIAPP_CONFIG_DIR: settingsFolder(dataFolder),
      ...options.env,
    },
    stdio: 'ignore',
    windowsHide: false,
  });
  const exited = new Promise<number | null>((resolve) => child.once('exit', (code) => resolve(code)));
  return {
    child,
    dataFolder,
    exited,
    cleanUp() {
      try {
        if (child.pid && child.exitCode === null) killTree(child.pid);
        const usesFolder = (process: ProcessInfo) => process.commandLine.includes(dataFolder);
        for (const process of listProcesses().filter(usesFolder)) killTree(process.pid);
      } finally {
        if (!options.dataFolder) removeFolder(dataFolder);
      }
    },
  };
}

// Starts the app and measures the time until its window shows the given
// title, which happens only after the page rendered the version (plan,
// "Data flow"). A PowerShell watcher is started and made ready first, so its
// own start-up is not counted; it polls every 20 ms. Resolves with the
// milliseconds, or null if the title did not appear within the limit. The
// app is closed afterwards.
export async function measureStartup(
  exe: string,
  title: string,
  limitMs: number,
  dataFolder: string,
): Promise<number | null> {
  const script = `[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$ProgressPreference = 'SilentlyContinue'
${WINDOWS_TYPE}
$expected = '${title.replace(/'/g, "''")}'
[Console]::Out.WriteLine('READY'); [Console]::Out.Flush()
$target = [uint32][Console]::In.ReadLine()
$watch = [Diagnostics.Stopwatch]::StartNew()
while ($watch.ElapsedMilliseconds -lt ${limitMs}) {
  if (@([MediappTestWindows]::Visible($target) | ForEach-Object { $_.Value }) -contains $expected) {
    [Console]::Out.WriteLine("SEEN"); [Console]::Out.Flush(); exit 0
  }
  Start-Sleep -Milliseconds 20
}
[Console]::Out.WriteLine('TIMEOUT'); [Console]::Out.Flush()
`;
  const watcher = spawn(
    'powershell.exe',
    ['-NoProfile', '-NonInteractive', '-EncodedCommand', Buffer.from(script, 'utf16le').toString('base64')],
    { stdio: ['pipe', 'pipe', 'ignore'] },
  );
  let output = '';
  const nextLine = (wanted: string[]) =>
    new Promise<string>((resolve, reject) => {
      const check = () => {
        const line = wanted.find((word) => output.includes(word));
        if (line) {
          watcher.stdout.off('data', onData);
          resolve(line);
        }
      };
      const onData = (chunk: Buffer) => {
        output += chunk.toString('utf8');
        check();
      };
      watcher.stdout.on('data', onData);
      // 'close' comes after the last output was read ('exit' can come
      // before it), so a final SEEN is never lost.
      watcher.once('close', () => {
        check();
        reject(new Error(`The PowerShell watcher stopped: ${output}`));
      });
      check();
    });

  await nextLine(['READY']);
  const started = performance.now();
  const app = startWithOwnData(exe, [], { dataFolder });
  watcher.stdin.write(`${app.child.pid}\n`);
  try {
    const result = await nextLine(['SEEN', 'TIMEOUT']);
    const elapsed = performance.now() - started;
    if (result !== 'SEEN') return null;
    // Close it as a person does, and let the WebView2 helpers finish on
    // their own, so the next start finds the data as an ordinary second
    // start would. cleanUp stays the fallback.
    closeWindows(app.child.pid!);
    await exitWithin(app, 15_000);
    await waitUntilGone((process) => process.commandLine.includes(dataFolder), 15_000);
    return elapsed;
  } finally {
    watcher.kill();
    app.cleanUp();
  }
}

// Resolves with the exit code, or with "timeout" after the given time.
// The timer is cleared, so a finished wait keeps nothing alive.
export async function exitWithin(app: StartedApp, timeoutMs: number): Promise<number | null | 'timeout'> {
  let timer: ReturnType<typeof setTimeout> | undefined;
  try {
    return await Promise.race([
      app.exited,
      new Promise<'timeout'>((resolve) => {
        timer = setTimeout(() => resolve('timeout'), timeoutMs);
      }),
    ]);
  } finally {
    clearTimeout(timer);
  }
}
