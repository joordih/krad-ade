const { createHash } = require("node:crypto")
const fs = require("node:fs")
const path = require("node:path")
const { execFileSync } = require("node:child_process")
const { createRequire } = require("node:module")

const measureBaselines = require("./baselines.cjs")
const root = path.resolve(__dirname, "../..")
const design = path.join(__dirname, "redesign")
const base = path.join(root, "target", "rune-parity")
const retina = process.argv.includes("--retina")
const scale = retina ? 2 : 1
const { artboards } = require("./redesign/canvas.json")
const sceneName = board => board.file.slice(4, -8).replace("NewChat", "New-Chat").toLowerCase()
const boards = artboards.filter(board => board.page === "v2")
const filter = process.argv.find(arg => arg.startsWith("--scene="))?.slice("--scene=".length)
const selected = filter === undefined ? boards : boards.filter(board => sceneName(board) === filter)

const out = base + (retina ? "-retina" : "") + (filter ? "-" + filter : "")
const local = createRequire(path.join(base, "package.json"))
const fps = 60
const prerollMs = retina ? 100 : 110
const releaseMs = prerollMs + (retina ? 1000 / fps : 0)
const { chromium } = local("playwright-core")
const { PNG } = local("pngjs")
const binary = path.join(root, "target", "debug", process.platform === "win32" ? "krad-rune.exe" : "krad-rune")
const origin = "https://fixture.test"
const fonts = ["Inter-Regular", "Inter-Medium", "Inter-SemiBold", "IBMPlexMono-Regular", "IBMPlexMono-Medium"]
const faces = fonts.map(name => {
  const family = name.startsWith("Inter") ? "Inter" : "IBM Plex Mono"
  const weight = name.endsWith("SemiBold") ? 600 : name.endsWith("Medium") ? 500 : 400
  const bytes = fs.readFileSync(path.join(root, "assets/fonts", name + ".ttf"))
  return `@font-face{font-family:"${family}";font-weight:${weight};src:url(data:font/ttf;base64,${bytes.toString("base64")})}`
}).join("\n")

function digest(bytes) {
  return createHash("sha256").update(bytes).digest("hex")
}

function fileHash(file) {
  return digest(fs.readFileSync(file))
}

const cases = {
  session: [
    ["Terminal"], ["Model", "anthropic /"], ["Toggle sidebar"],
    ["tools", "Explored 3 files"], ["Send", "Send", 5500],
  ],
  "new-chat": [["Command palette"]],
  notes: [["Edit"], ["Outline"], ["Graph"], ["Event bus"]],
  settings: [["Appearance"], ["Harnesses"]],
  kraddie: [["Keepsakes"], ["Compass"], ["Chats"], ["Cost"]],
  review: [["Changes"], ["Pipeline"], ["Commits"], ["approve", "Approve"], ["resolve-Iris", "Resolve"]],
  automations: [["Advisory watch"]],
  variants: [["keep-B", "Keep this one", 900, 1]],
  attention: [["Asks"], ["Errors"], ["Finished"]],
  motion: [
    ["play-all", "Play all", 1300],
    ["Pointer-tied: drag follow, list highlight", "instant", 200, 0, "instant"],
    ["Small controls: tab pill, toggles, indicators", "snap", 400, 0, "snap"],
    ["Default state change, panel faces", "settle", 450, 0, "settle"],
    ["Siblings closing a gap, containers resizing", "reflow", 600, 0, "reflow"],
    ["Sidebar, sheets, pages travelling", "glide", 500, 0, "glide"],
    ["Composer into permission dock, chip into panel", "morph", 450, 0, "morph"],
    ["Presses and confirmations, attention dot", "pop", 400, 0, "pop"],
    ["Odometer digits, status word drums", "roll", 550, 0, "roll"],
    ["Slow reveals only, never utility UI", "drift", 1200, 0, "drift"],
  ],
  editor: [["utilities", "Toggle utilities panel"], ["client.rs"]],
}

async function reference(page, file, [key, label = key, delay = 650, index = 0]) {
  await page.mouse.move(0, 0)
  await page.goto(origin + "/" + file)
  await page.locator(".rk").waitFor()
  await page.evaluate(() => document.fonts.ready)
  if (key && retina) {
    await page.evaluate(() => {
      window.startingAnimations = new Set(document.getAnimations())
    })
    await page.clock.runFor(prerollMs)
  }
  if (key) {
    let target = page.locator("button").filter({ hasText: label }).nth(index)
    if (!await target.count()) target = page.getByLabel(label, { exact: true }).nth(index)
    if (!await target.count()) target = page.getByText(label).nth(index)
    await target.click()
    await page.mouse.move(0, 0)
    await page.clock.runFor(delay)
  }
  await page.evaluate(async ({ elapsed, release }) => {
    const animations = document.getAnimations()
    for (const animation of animations) {
      const ms = elapsed + (window.startingAnimations?.has(animation) ? release : 0)
      if (animation.effect.getComputedTiming().endTime <= ms) {
        animation.finish()
        continue
      }
      animation.pause()
      animation.currentTime = ms
    }
    await Promise.all(animations.map(animation => animation.ready))
  }, { elapsed: key ? delay : 0, release: prerollMs })
  return page.screenshot({ caret: "hide" })
}

function native(scene, dir, [key, , delay = 650]) {
  const snap = path.join(dir, "rune.png")
  const args = ["--scene", scene, "--fps", String(fps), "--scale", String(scale), "--snap", snap]
  if (key) {
    const script = path.join(dir, "events.json")
    const events = [
      { t: retina ? 0.05 : 0.08, type: "tap", key, hold: retina ? releaseMs / 1000 - 0.05 : 0.03 },
      { t: 0.12, type: "move", x: 0, y: 0 },
    ]
    fs.writeFileSync(script, JSON.stringify({ events }))
    args.push("--script", script, "--at", String((prerollMs + delay) / 1000))
  }
  execFileSync(binary, args, { cwd: root, stdio: "pipe" })
  return fs.readFileSync(snap)
}

function compare(dir, expected, actual, width, height, output = "diff.png") {
  const a = PNG.sync.read(expected)
  const b = PNG.sync.read(actual)
  if ([a, b].some(img => img.width !== width || img.height !== height)) {
    throw new Error("Unexpected size for " + dir)
  }
  const diff = new PNG({ width, height })
  let changed = 0
  let sum = 0
  for (let i = 0; i < a.data.length; i += 4) {
    let max = 0
    for (let c = 0; c < 4; c++) {
      const delta = Math.abs(a.data[i + c] - b.data[i + c])
      max = Math.max(max, delta)
      diff.data[i + c] = delta
    }
    diff.data[i + 3] = 255
    if (max) changed++
    sum += max
  }
  fs.writeFileSync(path.join(dir, output), PNG.sync.write(diff))
  return { changed, meanMaxChannelError: sum / (width * height) }
}

function verifyMotionRows(engine) {
  function pixels(state) {
    const file = path.join(out, "motion", state, engine + ".png")
    const { data } = PNG.sync.read(fs.readFileSync(file))
    return new Uint32Array(data.buffer, data.byteOffset, data.byteLength / 4)
  }
  const initial = pixels("initial")
  const all = pixels("play-all")
  const combined = initial.slice()
  for (const [, , , , name] of cases.motion.slice(1)) {
    const row = pixels(name)
    let moved = false
    for (let i = 0; i < row.length; i++) {
      if (row[i] === initial[i]) continue
      if (combined[i] !== initial[i] || row[i] !== all[i]) {
        throw new Error(engine + " · " + name + " differs from Play all at pixel " + i)
      }
      combined[i] = row[i]
      moved = true
    }
    if (!moved) throw new Error(engine + " · inactive row " + name)
  }
  if (!combined.every((value, i) => value === all[i])) {
    throw new Error(engine + " · the nine rows do not reproduce Play all")
  }
}

async function verify() {
  if (!selected.length) throw new Error("Unknown scene " + filter)
  fs.mkdirSync(out, { recursive: true })
  const browser = await chromium.launch({ executablePath: process.argv[2] })
  const results = []
  const sources = ["canvas.json", ...fs.readdirSync(path.join(design, "_runtime")).map(name => "_runtime/" + name)]
  const manifest = {
    platform: process.platform, arch: process.arch, browser: browser.version(), scenes: selected.map(sceneName), scale, fps, prerollMs, releaseMs,
    binary: fileHash(binary), verifier: fileHash(__filename), baselines: fileHash(require.resolve("./baselines.cjs")), fonts: digest(faces),
    sources: Object.fromEntries(sources.map(name => [name, fileHash(path.join(design, name))])),
  }
  fs.writeFileSync(path.join(out, "inputs.json"), JSON.stringify(manifest, null, 2))
  try {
    for (const board of selected) {
      const scene = sceneName(board)
      const width = board.w * scale
      const height = board.h * scale
      const page = await browser.newPage({ deviceScaleFactor: scale, viewport: { width: board.w, height: board.h } })
      await page.clock.install({ time: new Date("2026-01-01T00:00:00Z") })
      await page.clock.pauseAt(new Date("2026-01-01T00:00:01Z"))
      await page.route("**/*", route => {
        const url = new URL(route.request().url())
        if (url.hostname === "fonts.googleapis.com") {
          return route.fulfill({ contentType: "text/css", body: faces })
        }
        if (url.origin === origin && (url.pathname === "/" + board.file || url.pathname.startsWith("/_runtime/"))) {
          return route.fulfill({ path: path.join(design, url.pathname) })
        }
        return route.abort()
      })
      const steps = [[], ...cases[scene]]
      if (retina && scene === "kraddie") {
        for (const ms of [100, 200, 300]) steps.push(["Compass", "Compass", ms, 0, "transition-" + ms])
      }
      for (const step of steps) {
        const state = step[4] ?? step[0] ?? "initial"
        const dir = path.join(out, scene, state)
        fs.mkdirSync(dir, { recursive: true })
        const expected = await reference(page, board.file, step)
        fs.writeFileSync(path.join(dir, "reference.png"), expected)
        const actual = native(scene, dir, step)
        const result = compare(dir, expected, actual, width, height)
        await measureBaselines(page, scale, dir, PNG.sync.read(expected), PNG.sync.read(actual))
        const repeated = {}
        for (const [name, first, second] of [
          ["reference", expected, await reference(page, board.file, step)],
          ["rune", actual, native(scene, dir, step)],
        ]) {
          fs.writeFileSync(path.join(dir, name + "-repeat.png"), second)
          const delta = compare(dir, first, second, width, height, name + "-repeat-diff.png")
          repeated[name] = { first: digest(first), second: digest(second), ...delta }
          if (delta.changed) console.warn("Unstable", scene, state, name, delta.changed)
        }
        results.push({
          scene, state, ...result, repeated,
          file: board.file, source: fileHash(path.join(design, board.file)),
          width, height, step,
        })
        console.log(scene, state, result.changed, result.meanMaxChannelError.toFixed(3))
      }
      await page.close()
      if (scene === "motion") {
        verifyMotionRows("reference")
        verifyMotionRows("rune")
      }
    }
    if (manifest.binary !== fileHash(binary)) throw new Error("Rune binary changed during verification")
    fs.writeFileSync(path.join(out, "results.json"), JSON.stringify(results, null, 2))
    if (results.some(r => r.changed || r.repeated.reference.changed || r.repeated.rune.changed)) process.exitCode = 1
  } finally {
    await browser.close()
  }
}

verify().catch(error => {
  console.error(error)
  process.exitCode = 2
})
