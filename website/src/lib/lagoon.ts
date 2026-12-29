import source from '../examples/lagoon.hlsl?raw'

// This particular Gallery shader uses a small subset shared by GLSL and
// HLSL. Keep one source of the math, with explicit casts for GLSL ES.
const vertex = 'attribute vec2 p; void main() { gl_Position = vec4(p,0.,1.); }'
const fragment = `precision highp float;
uniform vec2 size, resolution;
uniform float time;
uniform vec4 params[4];
float saturate(float a) { return clamp(a,0.,1.); }
${source
  .replaceAll('float2', 'vec2')
  .replaceAll('float3', 'vec3')
  .replaceAll('float4', 'vec4')
  .replaceAll('[unroll]', '')
  .replaceAll('lerp(', 'mix(')
  .replaceAll('frac(', 'fract(')
  .replaceAll('(float)i', 'float(i)')
  .replaceAll('2.2*i', '2.2*float(i)')
  .replaceAll('side+seed', 'float(side)+seed')
  .replaceAll('*side', '*float(side)')}
void main() {
  vec2 uv = gl_FragCoord.xy / resolution;
  gl_FragColor = shade(vec2(uv.x, 1. - uv.y));
}`

export type Paint = (time: number, params: Float32Array) => void

export function webGL(canvas: HTMLCanvasElement): Paint | null {
  const gl = canvas.getContext('webgl', {
    alpha: false,
    antialias: false,
    depth: false,
    powerPreference: 'low-power',
  })
  if (!gl) return null
  const program = gl.createProgram()
  if (!program) return null
  for (const [type, code] of [
    [gl.VERTEX_SHADER, vertex],
    [gl.FRAGMENT_SHADER, fragment],
  ] as const) {
    const part = gl.createShader(type)
    if (!part) return null
    gl.shaderSource(part, code)
    gl.compileShader(part)
    if (!gl.getShaderParameter(part, gl.COMPILE_STATUS)) {
      console.warn(gl.getShaderInfoLog(part))
      return null
    }
    gl.attachShader(program, part)
    gl.deleteShader(part)
  }
  gl.linkProgram(program)
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null
  gl.useProgram(program)
  const stream = gl.createBuffer()
  gl.bindBuffer(gl.ARRAY_BUFFER, stream)
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW)
  const attr = gl.getAttribLocation(program, 'p')
  gl.enableVertexAttribArray(attr)
  gl.vertexAttribPointer(attr, 2, gl.FLOAT, false, 0, 0)
  const resolution = gl.getUniformLocation(program, 'resolution')
  const size = gl.getUniformLocation(program, 'size')
  const clock = gl.getUniformLocation(program, 'time')
  const slots = gl.getUniformLocation(program, 'params[0]')
  return (t, params) => {
    const w = canvas.width,
      h = canvas.height
    gl.viewport(0, 0, w, h)
    gl.uniform2f(resolution, w, h)
    gl.uniform2f(size, w, h)
    gl.uniform1f(clock, t)
    gl.uniform4fv(slots, params)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
  }
}

// Reduced-detail drawing for browsers with WebGL disabled. The sun and
// palette still come from the Rust demo and all input controls stay active.
export function software(canvas: HTMLCanvasElement): Paint {
  const ctx = canvas.getContext('2d')!
  return (t, v) => {
    const w = canvas.width,
      h = canvas.height
    const color = (i: number) => `rgb(${v[i] * 255},${v[i + 1] * 255},${v[i + 2] * 255})`
    const x = w * v[3],
      y = h * v[7],
      base = h * 0.61
    const sky = ctx.createLinearGradient(0, 0, 0, base)
    sky.addColorStop(0, color(0))
    sky.addColorStop(0.7, color(8))
    sky.addColorStop(1, color(4))
    ctx.fillStyle = sky
    ctx.fillRect(0, 0, w, h)
    const glow = ctx.createRadialGradient(x, y, 0, x, y, h * 0.39)
    glow.addColorStop(0, '#ffffdd')
    glow.addColorStop(0.25, '#ffe6a59a')
    glow.addColorStop(1, '#ffd59a00')
    ctx.fillStyle = glow
    ctx.fillRect(0, 0, w, h)
    ctx.fillStyle = '#fff9de'
    ctx.beginPath()
    ctx.arc(x, y, h * 0.064, 0, 2 * Math.PI)
    ctx.fill()
    for (let i = 0; i < 4; i++) {
      ctx.beginPath()
      ctx.moveTo(0, base)
      for (let k = 0; k <= w + 2; k += 2) {
        const u = k / w
        const ridge =
          0.44 +
          i * 0.05 -
          0.16 * Math.abs(u - 0.5) +
          0.035 * Math.sin(u * 11 + 2 * i) +
          0.019 * Math.cos(29 * u + i) +
          0.005 * Math.sin(110 * u + 5 * i) +
          0.002 * Math.sin(230 * u + 2 * i)
        ctx.lineTo(k, h * ridge)
      }
      ctx.lineTo(w, base)
      ctx.closePath()
      ctx.globalAlpha = 0.32 + i * 0.19
      ctx.fillStyle = color(12)
      ctx.fill()
    }
    ctx.globalAlpha = 1
    const lake = ctx.createLinearGradient(0, base, 0, h)
    lake.addColorStop(0, color(8))
    lake.addColorStop(1, color(12))
    ctx.fillStyle = lake
    ctx.fillRect(0, base, w, h - base)
    for (let i = 0; i < 175; i++) {
      const d = i / 175,
        dy = (d + 0.002 * Math.sin(61 * i + t * 2)) * (h - base)
      const dx = (Math.sin(i * 72 + t) + Math.sin(i * 18 + t * 1.8)) * (0.01 + d * 0.055) * w
      ctx.fillStyle = i % 2 ? '#ffffcb' : color(4)
      ctx.globalAlpha = (0.35 + 0.24 * Math.sin(i * 33 + t * 3)) * (1 - d)
      const width = w * (0.005 + Math.pow(Math.sin(17 * i), 4) * 0.085) * (1 + d)
      ctx.fillRect(x + dx - width * 0.5, base + dy, width, Math.max(1, h * 0.004))
    }
    ctx.globalAlpha = 1
  }
}
