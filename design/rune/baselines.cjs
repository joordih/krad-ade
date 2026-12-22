const fs = require("node:fs")
const path = require("node:path")

async function measureBaselines(page, scale, dir, reference, rune) {
  const regions = await page.evaluate(() => {
    const walker = document.createTreeWalker(document.querySelector(".rk"), NodeFilter.SHOW_TEXT)
    const result = []
    const range = document.createRange()
    while (walker.nextNode()) {
      const node = walker.currentNode
      const parent = node.parentElement
      const text = node.textContent.trim()
      if (!text || !parent.checkVisibility({ opacityProperty: true, visibilityProperty: true })) continue
      range.selectNodeContents(node)
      const style = getComputedStyle(parent)
      const font = style.fontFamily.split(",")[0].replaceAll('"', "")
      for (const rect of range.getClientRects()) {
        const { x, y, width, height } = rect
        if (width <= 0 || height <= 0) continue
        result.push({ text, font, size: parseFloat(style.fontSize), x, y, width, height })
      }
    }
    return result
  })
  const { width, height } = reference
  const offsets = [0, -1, 1, -2, 2, -3, 3, -4, 4]
  const rows = []
  for (const region of regions) {
    const left = Math.max(0, Math.floor(region.x * scale))
    const right = Math.min(width, Math.ceil((region.x + region.width) * scale))
    const top = Math.max(4, Math.floor(region.y * scale))
    const bottom = Math.min(height - 4, Math.ceil((region.y + region.height) * scale))
    if (left >= right || top >= bottom) continue
    const errors = offsets.map(dy => {
      let sum = 0
      for (let y = top; y < bottom; y++) {
        for (let x = left; x < right; x++) {
          const pixel = (y * width + x) * 4
          const other = pixel + dy * width * 4
          for (let channel = 0; channel < 3; channel++) {
            sum += Math.abs(reference.data[pixel + channel] - rune.data[other + channel])
          }
        }
      }
      return sum
    })
    const best = Math.min(...errors)
    rows.push({ ...region, dy: offsets[errors.indexOf(best)], error: errors[0], best })
  }
  fs.writeFileSync(path.join(dir, "baselines.json"), JSON.stringify(rows, null, 2))
}

module.exports = measureBaselines
