// Loads the native module built by `rust-anything build`.
const native = require('./post_core_napi.node')

// Structured values cross as JSON text. JSON has no `undefined`, NaN, -0, bigint, Date, Map, Set
// or bytes, and Rust strings no lone surrogates: those travel as one-key marker objects
// (`{"$undefined": true}`, `{"$num": "NaN"}`, `{"$map": [[k, v]]}`, `{"$bytes": [...]}`, a RegExp
// as `{"$regexp": {"source": "a+", "flags": "g"}}`, ...),
// the same markers recordings use. Plain marker-shaped objects are escaped under `$object`.
const MARKERS = ['$undefined', '$utf16', '$num', '$bigint', '$date', '$regexp', '$bytes', '$buffer', '$map', '$set', '$object']
const single = (v, key) => Object.keys(v).length === 1 && key in v
const looksLikeMarker = v => {
  const keys = Object.keys(v)
  return keys.length === 1 && MARKERS.includes(keys[0])
}
const enc = (v, key = '', skipToJson = false) => {
  if (v === undefined) return { $undefined: true }
  if (typeof v === 'bigint') return { $bigint: String(v) }
  if (typeof v === 'number') return Number.isFinite(v) && !Object.is(v, -0) ? v : { $num: Object.is(v, -0) ? '-0' : String(v) }
  if (typeof v === 'string' && !v.isWellFormed()) return { $utf16: Array.from({ length: v.length }, (_, i) => v.charCodeAt(i)) }
  if (v === null || typeof v !== 'object') return v
  if (Array.isArray(v)) return v.map((x, i) => enc(x, String(i)))
  if (v instanceof Date) return { $date: Number.isNaN(v.getTime()) ? 'Invalid' : v.toISOString() }
  if (v instanceof RegExp) return { $regexp: { source: v.source, flags: v.flags } }
  if (typeof Buffer !== 'undefined' && Buffer.isBuffer(v)) return { $buffer: Array.from(v) }
  if (v instanceof Uint8Array) return { $bytes: Array.from(v) }
  if (v instanceof Map) return { $map: [...v].map(([k, x]) => [enc(k), enc(x)]) }
  if (v instanceof Set) return { $set: [...v].map(x => enc(x)) }
  if (!skipToJson && typeof v.toJSON === 'function') return enc(v.toJSON(key), key, true)
  const plain = Object.fromEntries(
    Object.entries(v)
      .filter(([, x]) => typeof x !== 'function')
      .map(([k, x]) => [k, enc(x, k)])
  )
  return looksLikeMarker(plain) ? { $object: plain } : plain
}
const encode = v => JSON.stringify(enc(v))
const revive = v => Array.isArray(v) ? v.map(revive)
  : v !== null && typeof v === 'object'
    ? (single(v, '$object') && v.$object !== null && typeof v.$object === 'object' && !Array.isArray(v.$object)
        ? Object.fromEntries(Object.entries(v.$object).map(([k, x]) => [k, revive(x)]))
      : single(v, '$undefined') ? undefined
      : single(v, '$utf16') ? fromUnits(v.$utf16)
      : single(v, '$num') ? Number(v.$num)
      : single(v, '$bigint') ? BigInt(v.$bigint)
      : single(v, '$date') ? new Date(v.$date)
      : single(v, '$regexp') && v.$regexp !== null && typeof v.$regexp === 'object' ? new RegExp(v.$regexp.source, v.$regexp.flags)
      : single(v, '$bytes') ? Uint8Array.from(v.$bytes)
      : single(v, '$buffer') ? Buffer.from(v.$buffer)
      : single(v, '$map') ? new Map(v.$map.map(([k, x]) => [revive(k), revive(x)]))
      : single(v, '$set') ? new Set(v.$set.map(revive))
      : Object.fromEntries(Object.entries(v).map(([k, x]) => [k, revive(x)])))
    : v
// Most results carry no marker: skip the walk unless the text has one.
const decode = text => {
  const value = JSON.parse(text)
  return text.includes('"$') ? revive(value) : value
}
const fromUnits = (units) => {
  let out = ''
  for (let i = 0; i < units.length; i += 8192)
    out += String.fromCharCode.apply(null, Array.prototype.slice.call(units, i, i + 8192))
  return out
}

module.exports = { ...native }
const specs = {
  platformAxes: [[0], 'json', false],
  dialAxes: [[1], 'json', false],
  tokenize: [[0], 'json', false],
  sentenceRanges: [[1], 'json', false],
  stem: [[0], 'json', false],
  textAttention: [[1, 1, 1, 0], 'json', false],
  modelAttention: [[0, 1, 1, 1], 'json', false],
  postStats: [[0, 0], 'json', false],
  continuePrompt: [[0, 0, 0, 0, 0, 1], 'raw', false],
  predictPrompt: [[0, 0, 0, 0, 0, 1], 'raw', false],
  scanPrompt: [[0, 1], 'raw', false],
  normalizePredictions: [[1, 0], 'json', false],
  normalizeAxes: [[1, 0], 'json', false],
  sseSplit: [[0], 'json', false],
  demoContinue: [[0, 0, 0, 0, 1, 0, 0, 0], 'json', false],
  demoPredict: [[0, 0, 0, 0, 0, 0], 'json', false],
}
const classes = {

}
const convert = result => result === 'json' ? decode : result === 'units' ? fromUnits : x => x
// An omitted structured argument is `undefined`, not a missing value.
const prepare = (a, structured) => Array.from({ length: Math.max(a.length, structured.length) }, (_, i) => structured[i] ? encode(a[i]) : a[i])
// Functions: [structured arguments, result kind, async].
for (const [name, [structured, result, isAsync]] of Object.entries(specs)) {
  const call = native[name]
  const out = convert(result)
  module.exports[name] = isAsync
    ? async (...a) => out(await call(...prepare(a, structured)))
    : (...a) => out(call(...prepare(a, structured)))
}
// Classes: a JS class around the native one, converting arguments and results.
const INNER = Symbol('native')
for (const [name, [ctor, methods]] of Object.entries(classes)) {
  const Native = native[name]
  const Wrapped = { [name]: class { constructor(...a) { this[INNER] = new Native(...prepare(a, ctor)) } } }[name]
  for (const [method, [structured, result]] of Object.entries(methods)) {
    const out = convert(result)
    Wrapped.prototype[method] = function (...a) { return out(this[INNER][method](...prepare(a, structured))) }
  }
  module.exports[name] = Wrapped
}
const effects = {

}
const kindOf = v => Array.isArray(v) ? 'array' : v instanceof Map ? 'map' : v instanceof Set ? 'set'
  : v instanceof Date ? 'date' : ArrayBuffer.isView(v) ? 'typed'
  : v !== null && typeof v === 'object' ? 'object' : 'value'
const merge = (old, fresh) => kindOf(old) !== 'value' && kindOf(old) === kindOf(fresh) && copyBack(old, fresh) ? old : fresh
const copyBack = (target, source) => {
  switch (kindOf(target)) {
    case 'array':
      target.length = source.length
      for (let i = 0; i < source.length; i++) target[i] = merge(target[i], source[i])
      return true
    case 'object': {
      const keys = Object.keys(source)
      const same = Object.keys(target).length === keys.length && Object.keys(target).every((k, i) => k === keys[i])
      const old = { ...target }
      if (!same) for (const k of Object.keys(target)) delete target[k]
      for (const k of keys) target[k] = merge(old[k], source[k])
      return true
    }
    case 'map': {
      const old = new Map(target)
      target.clear()
      for (const [k, v] of source) target.set(k, merge(old.get(k), v))
      return true
    }
    case 'set':
      target.clear()
      for (const v of source) target.add(v)
      return true
    case 'date':
      target.setTime(source.getTime())
      return true
    case 'typed':
      if (target.length !== source.length) return false
      for (let i = 0; i < source.length; i++) target[i] = source[i]
      return true
  }
  return false
}
for (const [name, [structured, changed, isAsync]] of Object.entries(effects)) {
  const call = native[name]
  const finish = (a, text) => {
    const r = decode(text)
    for (const i of changed) if (r.after[i] !== undefined || String(i) in r.after) copyBack(a[i], r.after[i])
    if (r.stdout) process.stdout.write(r.stdout)
    if (r.error !== null) throw new Error(r.error)
    return r.ret
  }
  module.exports[name] = isAsync
    ? async (...a) => finish(a, await call(...prepare(a, structured)))
    : (...a) => finish(a, call(...prepare(a, structured)))
}

// The binary wire (see rust-anything's `wire.rs`): arguments are written into `wIn`, results read
// from `wOut`; both are registered with the native module once.
let wIn = new Uint8Array(1 << 16), wOut = new Uint8Array(1 << 16)
// Its own ArrayBuffer: Bun (JavaScriptCore) may relocate a small typed array whose `.buffer`
// nobody read, and Rust then reads a length of 0 and reports `wire data ended early`.
const wLen = new Uint32Array(new ArrayBuffer(8))
let iv = new DataView(wIn.buffer), ov = new DataView(wOut.buffer), at = 0, p = 0
native.rustAnythingWireInit(wIn, wOut, wLen)
const regrow = () => native.rustAnythingWireInit(wIn, wOut, wLen)
// Runs a wire function; a result larger than `wOut` is fetched once `wOut` has grown.
const wireCall = fn => {
  if (wLen[1] !== 1) regrow()
  wLen[0] = at
  const n = fn()
  if (Number.isNaN(n)) return false
  if (n === Infinity) {
    p = 0
    throw new Error(rStr())
  }
  if (n < 0) {
    wOut = new Uint8Array(Math.max(wOut.length * 2, -n))
    ov = new DataView(wOut.buffer)
    native.rustAnythingWireInit(wIn, wOut, wLen)
    native.rustAnythingWireFlush()
  }
  p = 0
  return true
}

let busy = false
const need = n => {
  if (at + n <= wIn.length) return
  const grown = new Uint8Array(Math.max(wIn.length * 2, at + n))
  grown.set(wIn)
  wIn = grown
  iv = new DataView(wIn.buffer)
  regrow()
}
const wU8 = v => { need(1); iv.setUint8(at++, v) }
const wU32 = v => { need(4); iv.setUint32(at, v, true); at += 4 }
const wF64 = v => { need(8); iv.setFloat64(at, v, true); at += 8 }
const wUnits = s => {
  need(4 + 2 * s.length)
  iv.setUint32(at, s.length, true)
  at += 4
  for (let i = 0; i < s.length; i++) { iv.setUint16(at, s.charCodeAt(i), true); at += 2 }
}
const wStr = s => { wU8(4); wUnits(s) }
// A bigint, RegExp, Map, Set or bytes has no tag of its own: it goes as the JSON text the JSON path sends
// for it (tag 8), so the rest of the call stays binary.
const wJson = v => { wU8(8); wUnits(JSON.stringify(enc(v))); return true }
// A Date goes as its time value (tag 9), and Rust gives the port the marker `enc` makes of it,
// `toISOString()` or 'Invalid'. Only while `getTime` and `toISOString` are V8's own, as they were
// when this file loaded: a Date whose methods were replaced goes as JSON text, through `enc`.
const ownCode = f => typeof f === 'function' && /\{\s*\[native code\]\s*\}$/.test(Function.prototype.toString.call(f))
const DATE_TIME = ownCode(Date.prototype.getTime) ? Date.prototype.getTime : null
const DATE_ISO = ownCode(Date.prototype.toISOString) ? Date.prototype.toISOString : null
const wDyn = v => {
  switch (typeof v) {
    case 'undefined': wU8(0); return true
    case 'boolean': wU8(v ? 3 : 2); return true
    case 'number': wU8(4); wF64(v); return true
    case 'string': wU8(5); wUnits(v); return true
    case 'bigint': return wJson(v)
    case 'object':
      if (v === null) { wU8(1); return true }
      if (Array.isArray(v)) {
        wU8(6); wU32(v.length)
        for (let i = 0; i < v.length; i++) if (!wDyn(v[i])) return false
        return true
      }
      if (v instanceof Date && v.getTime === DATE_TIME && v.toISOString === DATE_ISO) { wU8(9); wF64(v.getTime()); return true }
      if (v instanceof Date || v instanceof RegExp || v instanceof Map || v instanceof Set || v instanceof Uint8Array) return wJson(v)
      if (Object.getPrototypeOf(v) !== Object.prototype && Object.getPrototypeOf(v) !== null) return false
      {
        const keys = Object.keys(v)
        // A plain object shaped like a marker goes through JSON, which escapes it.
        if (keys.length === 1 && MARKERS.includes(keys[0])) return false
        wU8(7); wU32(keys.length)
        for (const k of keys) { wUnits(k); if (!wDyn(v[k])) return false }
        return true
      }
  }
  return false
}
const rU8 = () => ov.getUint8(p++)
const rU32 = () => { const v = ov.getUint32(p, true); p += 4; return v }
const rF64 = () => { const v = ov.getFloat64(p, true); p += 8; return v }
// ignoreBOM: a leading U+FEFF is part of the string, not a byte-order mark.
const utf16 = new TextDecoder('utf-16le', { ignoreBOM: true })
const rUnits = (wellFormed) => {
  const n = rU32()
  let s
  if (n > 24 && wellFormed) s = utf16.decode(wOut.subarray(p, p + 2 * n))
  else {
    s = ''
    for (let i = 0; i < n; i++) s += String.fromCharCode(ov.getUint16(p + 2 * i, true))
  }
  p += 2 * n
  return s
}
// Tag 1: a string from Rust (well-formed); 4: raw code units, lone surrogates included.
const rStr = () => rUnits(rU8() === 1)
const rDyn = () => {
  switch (rU8()) {
    case 0: return undefined
    case 1: return null
    case 2: return false
    case 3: return true
    case 4: return rF64()
    case 5: return rUnits(false)
    case 6: { const n = rU32(); const a = new Array(n); for (let i = 0; i < n; i++) a[i] = rDyn(); return a }
    case 7: { const n = rU32(); const o = {}; for (let i = 0; i < n; i++) { const k = rUnits(false); put(o, k, rDyn()) } return o }
    // A bigint, Date, Map, Set, bytes or escaped object: JSON text with its markers.
    case 8: return revive(JSON.parse(rStr()))
    // A Date whose marker text was `toISOString()` of this time value, or 'Invalid' (NaN). Rust
    // sends no other text this way: `revive` would have made `new Date(text)` of it, the same Date.
    case 9: return new Date(rF64())
  }
}
const put = (o, k, v) => {
  if (k === '__proto__') Object.defineProperty(o, k, { value: v, writable: true, enumerable: true, configurable: true })
  else o[k] = v
}

// `strengthWord`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.strengthWord
const call = native.strengthWordWire
const encode = (a0) => {
at = 0
if (typeof a0 !== 'number') return false
wF64(a0)
return true
}
const decode = () => {
let t
t = rStr()
return t
}
module.exports.strengthWord = { ["strengthWord"]: function (a0) {
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["strengthWord"]
}

// `clip`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.clip
const call = native.clipWire
const encode = (a0, a1) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
if (typeof a1 !== 'number') return false
wF64(a1)
return true
}
const decode = () => {
let t
t = rStr()
return t
}
module.exports.clip = { ["clip"]: function (a0, a1) {
  if (illFormed(a0)) throw new TypeError('argument 1 of clip has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["clip"]
}

// `wrapText`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.wrapText
const call = native.wrapTextWire
const encode = (a0, a1) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
if (typeof a1 !== 'number') return false
wF64(a1)
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
v0 = rStr()
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.wrapText = { ["wrapText"]: function (a0, a1) {
  if (illFormed(a0)) throw new TypeError('argument 1 of wrapText has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["wrapText"]
}

// `platformAxes`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.platformAxes
const call = native.platformAxesWire
const encode = (a0) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rStr()
o1["name"] = v1
break
}
case 1: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
v2 = rStr()
a2[i2] = v2
}
v1 = a2
}
o1["poles"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.platformAxes = { ["platformAxes"]: function (a0) {
  if (illFormed(a0)) throw new TypeError('argument 1 of platformAxes has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["platformAxes"]
}

// `platformTasks`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.platformTasks
const call = native.platformTasksWire
const encode = (a0) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
v0 = rStr()
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.platformTasks = { ["platformTasks"]: function (a0) {
  if (illFormed(a0)) throw new TypeError('argument 1 of platformTasks has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["platformTasks"]
}

// `taskHint`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.taskHint
const call = native.taskHintWire
const encode = (a0) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
return true
}
const decode = () => {
let t
t = rStr()
return t
}
module.exports.taskHint = { ["taskHint"]: function (a0) {
  if (illFormed(a0)) throw new TypeError('argument 1 of taskHint has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["taskHint"]
}

// `platformName`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.platformName
const call = native.platformNameWire
const encode = (a0) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
return true
}
const decode = () => {
let t
t = rStr()
return t
}
module.exports.platformName = { ["platformName"]: function (a0) {
  if (illFormed(a0)) throw new TypeError('argument 1 of platformName has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["platformName"]
}

// `dialAxes`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.dialAxes
const call = native.dialAxesWire
const encode = (a0) => {
at = 0
if (!Array.isArray(a0)) return false
wU8(1)
wU32(a0.length)
for (let i0 = 0; i0 < a0.length; i0++) {
const v0 = a0[i0]
if (v0 === null || typeof v0 !== 'object' || Array.isArray(v0) || (Object.getPrototypeOf(v0) !== Object.prototype && Object.getPrototypeOf(v0) !== null)) return false
{
const at1 = at
wU8(0)
let n1 = 0, r1 = 0
for (const k1 in v0) {
switch (k1) {
case "name": {
wU8(0)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'string') return false
wStr(f1)
break
}
case "poles": {
wU8(1)
r1++
const f1 = v0[k1]
if (!Array.isArray(f1)) return false
wU8(1)
wU32(f1.length)
for (let i2 = 0; i2 < f1.length; i2++) {
const v2 = f1[i2]
if (typeof v2 !== 'string') return false
wStr(v2)
}
break
}
default: return false
}
if (++n1 > 255) return false
}
if (r1 !== 2) return false
iv.setUint8(at1, n1)
}
}
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rStr()
o1["name"] = v1
break
}
case 1: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
v2 = rStr()
a2[i2] = v2
}
v1 = a2
}
o1["poles"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.dialAxes = { ["dialAxes"]: function (a0) {
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["dialAxes"]
}

// `tokenize`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.tokenize
const call = native.tokenizeWire
const encode = (a0) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rStr()
o1["w"] = v1
break
}
case 1: {
let v1
v1 = rStr()
o1["sp"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.tokenize = { ["tokenize"]: function (a0) {
  if (illFormed(a0)) throw new TypeError('argument 1 of tokenize has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["tokenize"]
}

// `sentenceRanges`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.sentenceRanges
const call = native.sentenceRangesWire
const encode = (a0) => {
at = 0
if (!Array.isArray(a0)) return false
wU8(1)
wU32(a0.length)
for (let i0 = 0; i0 < a0.length; i0++) {
const v0 = a0[i0]
if (v0 === null || typeof v0 !== 'object' || Array.isArray(v0) || (Object.getPrototypeOf(v0) !== Object.prototype && Object.getPrototypeOf(v0) !== null)) return false
{
const at1 = at
wU8(0)
let n1 = 0, r1 = 0
for (const k1 in v0) {
switch (k1) {
case "w": {
wU8(0)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'string') return false
wStr(f1)
break
}
case "sp": {
wU8(1)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'string') return false
wStr(f1)
break
}
default: return false
}
if (++n1 > 255) return false
}
if (r1 !== 2) return false
iv.setUint8(at1, n1)
}
}
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rF64()
o1["a"] = v1
break
}
case 1: {
let v1
v1 = rF64()
o1["b"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.sentenceRanges = { ["sentenceRanges"]: function (a0) {
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["sentenceRanges"]
}

// `stem`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.stem
const call = native.stemWire
const encode = (a0) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
return true
}
const decode = () => {
let t
{
const g0 = rU8()
if (g0 === 0) t = undefined
else if (g0 === 2) t = null
else {
t = rStr()
}
}
return t
}
module.exports.stem = { ["stem"]: function (a0) {
  if (illFormed(a0)) throw new TypeError('argument 1 of stem has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["stem"]
}

// `textAttention`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.textAttention
const call = native.textAttentionWire
const encode = (a0, a1, a2, a3) => {
at = 0
if (!Array.isArray(a0)) return false
wU8(1)
wU32(a0.length)
for (let i0 = 0; i0 < a0.length; i0++) {
const v0 = a0[i0]
if (v0 === null || typeof v0 !== 'object' || Array.isArray(v0) || (Object.getPrototypeOf(v0) !== Object.prototype && Object.getPrototypeOf(v0) !== null)) return false
{
const at1 = at
wU8(0)
let n1 = 0, r1 = 0
for (const k1 in v0) {
switch (k1) {
case "w": {
wU8(0)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'string') return false
wStr(f1)
break
}
case "sp": {
wU8(1)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'string') return false
wStr(f1)
break
}
default: return false
}
if (++n1 > 255) return false
}
if (r1 !== 2) return false
iv.setUint8(at1, n1)
}
}
if (!Array.isArray(a1)) return false
wU8(1)
wU32(a1.length)
for (let i0 = 0; i0 < a1.length; i0++) {
const v0 = a1[i0]
if (v0 === null || typeof v0 !== 'object' || Array.isArray(v0) || (Object.getPrototypeOf(v0) !== Object.prototype && Object.getPrototypeOf(v0) !== null)) return false
{
const at1 = at
wU8(0)
let n1 = 0, r1 = 0
for (const k1 in v0) {
switch (k1) {
case "a": {
wU8(0)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'number') return false
wF64(f1)
break
}
case "b": {
wU8(1)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'number') return false
wF64(f1)
break
}
default: return false
}
if (++n1 > 255) return false
}
if (r1 !== 2) return false
iv.setUint8(at1, n1)
}
}
if (!Array.isArray(a2)) return false
wU8(1)
wU32(a2.length)
for (let i0 = 0; i0 < a2.length; i0++) {
const v0 = a2[i0]
if (v0 === null || typeof v0 !== 'object' || Array.isArray(v0) || (Object.getPrototypeOf(v0) !== Object.prototype && Object.getPrototypeOf(v0) !== null)) return false
{
const at1 = at
wU8(0)
let n1 = 0, r1 = 0
for (const k1 in v0) {
switch (k1) {
case "a": {
wU8(0)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'number') return false
wF64(f1)
break
}
case "b": {
wU8(1)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'number') return false
wF64(f1)
break
}
default: return false
}
if (++n1 > 255) return false
}
if (r1 !== 2) return false
iv.setUint8(at1, n1)
}
}
if (!Array.isArray(a3)) return false
wU8(1)
wU32(a3.length)
for (let i0 = 0; i0 < a3.length; i0++) {
const v0 = a3[i0]
if (typeof v0 !== 'string') return false
wStr(v0)
}
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
v1 = rF64()
a1[i1] = v1
}
v0 = a1
}
o0["lineScore"] = v0
break
}
case 1: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
v1 = rF64()
a1[i1] = v1
}
v0 = a1
}
o0["pins"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.textAttention = { ["textAttention"]: function (a0, a1, a2, a3) {
  if (illFormed(a3)) throw new TypeError('argument 4 of textAttention has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 4 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2, a3) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["textAttention"]
}

// `modelAttention`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.modelAttention
const call = native.modelAttentionWire
const encode = (a0, a1, a2, a3) => {
at = 0
if (!Array.isArray(a0)) return false
wU8(1)
wU32(a0.length)
for (let i0 = 0; i0 < a0.length; i0++) {
const v0 = a0[i0]
if (typeof v0 !== 'number') return false
wF64(v0)
}
if (!Array.isArray(a1)) return false
wU8(1)
wU32(a1.length)
for (let i0 = 0; i0 < a1.length; i0++) {
const v0 = a1[i0]
if (v0 === null || typeof v0 !== 'object' || Array.isArray(v0) || (Object.getPrototypeOf(v0) !== Object.prototype && Object.getPrototypeOf(v0) !== null)) return false
{
const at1 = at
wU8(0)
let n1 = 0, r1 = 0
for (const k1 in v0) {
switch (k1) {
case "w": {
wU8(0)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'string') return false
wStr(f1)
break
}
case "sp": {
wU8(1)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'string') return false
wStr(f1)
break
}
default: return false
}
if (++n1 > 255) return false
}
if (r1 !== 2) return false
iv.setUint8(at1, n1)
}
}
if (!Array.isArray(a2)) return false
wU8(1)
wU32(a2.length)
for (let i0 = 0; i0 < a2.length; i0++) {
const v0 = a2[i0]
if (v0 === null || typeof v0 !== 'object' || Array.isArray(v0) || (Object.getPrototypeOf(v0) !== Object.prototype && Object.getPrototypeOf(v0) !== null)) return false
{
const at1 = at
wU8(0)
let n1 = 0, r1 = 0
for (const k1 in v0) {
switch (k1) {
case "a": {
wU8(0)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'number') return false
wF64(f1)
break
}
case "b": {
wU8(1)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'number') return false
wF64(f1)
break
}
default: return false
}
if (++n1 > 255) return false
}
if (r1 !== 2) return false
iv.setUint8(at1, n1)
}
}
if (!Array.isArray(a3)) return false
wU8(1)
wU32(a3.length)
for (let i0 = 0; i0 < a3.length; i0++) {
const v0 = a3[i0]
if (v0 === null || typeof v0 !== 'object' || Array.isArray(v0) || (Object.getPrototypeOf(v0) !== Object.prototype && Object.getPrototypeOf(v0) !== null)) return false
{
const at1 = at
wU8(0)
let n1 = 0, r1 = 0
for (const k1 in v0) {
switch (k1) {
case "a": {
wU8(0)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'number') return false
wF64(f1)
break
}
case "b": {
wU8(1)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'number') return false
wF64(f1)
break
}
default: return false
}
if (++n1 > 255) return false
}
if (r1 !== 2) return false
iv.setUint8(at1, n1)
}
}
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
v1 = rF64()
a1[i1] = v1
}
v0 = a1
}
o0["lineScore"] = v0
break
}
case 1: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
v1 = rF64()
a1[i1] = v1
}
v0 = a1
}
o0["pins"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.modelAttention = { ["modelAttention"]: function (a0, a1, a2, a3) {
  try {
    if (arguments.length <= 4 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2, a3) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["modelAttention"]
}

// `dimAngle`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.dimAngle
const call = native.dimAngleWire
const encode = (a0, a1) => {
at = 0
if (typeof a0 !== 'number') return false
wF64(a0)
if (typeof a1 !== 'number') return false
wF64(a1)
return true
}
const decode = () => {
let t
t = rF64()
return t
}
module.exports.dimAngle = { ["dimAngle"]: function (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["dimAngle"]
}

// `poleAngle`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.poleAngle
const call = native.poleAngleWire
const encode = (a0, a1) => {
at = 0
if (typeof a0 !== 'number') return false
wF64(a0)
if (typeof a1 !== 'number') return false
wF64(a1)
return true
}
const decode = () => {
let t
t = rF64()
return t
}
module.exports.poleAngle = { ["poleAngle"]: function (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["poleAngle"]
}

// `pointerAngle`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.pointerAngle
const call = native.pointerAngleWire
const encode = (a0, a1) => {
at = 0
if (typeof a0 !== 'number') return false
wF64(a0)
if (typeof a1 !== 'number') return false
wF64(a1)
return true
}
const decode = () => {
let t
t = rF64()
return t
}
module.exports.pointerAngle = { ["pointerAngle"]: function (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["pointerAngle"]
}

// `dialPick`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.dialPick
const call = native.dialPickWire
const encode = (a0, a1, a2) => {
at = 0
if (typeof a0 !== 'number') return false
wF64(a0)
if (typeof a1 !== 'number') return false
wF64(a1)
if (typeof a2 !== 'string') return false
wStr(a2)
return true
}
const decode = () => {
let t
t = rF64()
return t
}
module.exports.dialPick = { ["dialPick"]: function (a0, a1, a2) {
  if (illFormed(a2)) throw new TypeError('argument 3 of dialPick has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 3 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["dialPick"]
}

// `postStats`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.postStats
const call = native.postStatsWire
const encode = (a0, a1) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
if (typeof a1 !== 'string') return false
wStr(a1)
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
v0 = rF64()
o0["chars"] = v0
break
}
case 1: {
let v0
v0 = rF64()
o0["words"] = v0
break
}
case 2: {
let v0
v0 = rF64()
o0["lines"] = v0
break
}
case 3: {
let v0
v0 = rF64()
o0["seconds"] = v0
break
}
case 4: {
let v0
v0 = rF64()
o0["hashtags"] = v0
break
}
case 5: {
let v0
v0 = rStr()
o0["hook"] = v0
break
}
case 6: {
let v0
v0 = rF64()
o0["limit"] = v0
break
}
case 7: {
let v0
v0 = rU8() === 1
o0["over"] = v0
break
}
case 8: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
v1 = rStr()
a1[i1] = v1
}
v0 = a1
}
o0["warnings"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.postStats = { ["postStats"]: function (a0, a1) {
  if (illFormed(a0)) throw new TypeError('argument 1 of postStats has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a1)) throw new TypeError('argument 2 of postStats has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["postStats"]
}

// `systemPrompt`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.systemPrompt
const call = native.systemPromptWire
const encode = (a0, a1) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
if (typeof a1 !== 'string') return false
wStr(a1)
return true
}
const decode = () => {
let t
t = rStr()
return t
}
module.exports.systemPrompt = { ["systemPrompt"]: function (a0, a1) {
  if (illFormed(a0)) throw new TypeError('argument 1 of systemPrompt has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a1)) throw new TypeError('argument 2 of systemPrompt has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["systemPrompt"]
}

// `continuePrompt`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.continuePrompt
const call = native.continuePromptWire
const encode = (a0, a1, a2, a3, a4, a5) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
if (typeof a1 !== 'string') return false
wStr(a1)
if (typeof a2 !== 'string') return false
wStr(a2)
if (typeof a3 !== 'number') return false
wF64(a3)
if (!Array.isArray(a4)) return false
wU8(1)
wU32(a4.length)
for (let i0 = 0; i0 < a4.length; i0++) {
const v0 = a4[i0]
if (typeof v0 !== 'string') return false
wStr(v0)
}
if (!Array.isArray(a5)) return false
wU8(1)
wU32(a5.length)
for (let i0 = 0; i0 < a5.length; i0++) {
const v0 = a5[i0]
if (v0 === null || typeof v0 !== 'object' || Array.isArray(v0) || (Object.getPrototypeOf(v0) !== Object.prototype && Object.getPrototypeOf(v0) !== null)) return false
{
const at1 = at
wU8(0)
let n1 = 0, r1 = 0
for (const k1 in v0) {
switch (k1) {
case "dim": {
wU8(0)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'string') return false
wStr(f1)
break
}
case "pole": {
wU8(1)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'string') return false
wStr(f1)
break
}
case "strength": {
wU8(2)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'number') return false
wF64(f1)
break
}
default: return false
}
if (++n1 > 255) return false
}
if (r1 !== 3) return false
iv.setUint8(at1, n1)
}
}
return true
}
const decode = () => {
let t
t = rStr()
return t
}
module.exports.continuePrompt = { ["continuePrompt"]: function (a0, a1, a2, a3, a4, a5) {
  if (illFormed(a0)) throw new TypeError('argument 1 of continuePrompt has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a1)) throw new TypeError('argument 2 of continuePrompt has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a2)) throw new TypeError('argument 3 of continuePrompt has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a4)) throw new TypeError('argument 5 of continuePrompt has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 6 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2, a3, a4, a5) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["continuePrompt"]
}

// `predictPrompt`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.predictPrompt
const call = native.predictPromptWire
const encode = (a0, a1, a2, a3, a4, a5) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
if (typeof a1 !== 'string') return false
wStr(a1)
if (typeof a2 !== 'string') return false
wStr(a2)
if (typeof a3 !== 'string') return false
wStr(a3)
if (!Array.isArray(a4)) return false
wU8(1)
wU32(a4.length)
for (let i0 = 0; i0 < a4.length; i0++) {
const v0 = a4[i0]
if (typeof v0 !== 'string') return false
wStr(v0)
}
if (!Array.isArray(a5)) return false
wU8(1)
wU32(a5.length)
for (let i0 = 0; i0 < a5.length; i0++) {
const v0 = a5[i0]
if (v0 === null || typeof v0 !== 'object' || Array.isArray(v0) || (Object.getPrototypeOf(v0) !== Object.prototype && Object.getPrototypeOf(v0) !== null)) return false
{
const at1 = at
wU8(0)
let n1 = 0, r1 = 0
for (const k1 in v0) {
switch (k1) {
case "dim": {
wU8(0)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'string') return false
wStr(f1)
break
}
case "pole": {
wU8(1)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'string') return false
wStr(f1)
break
}
case "strength": {
wU8(2)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'number') return false
wF64(f1)
break
}
default: return false
}
if (++n1 > 255) return false
}
if (r1 !== 3) return false
iv.setUint8(at1, n1)
}
}
return true
}
const decode = () => {
let t
t = rStr()
return t
}
module.exports.predictPrompt = { ["predictPrompt"]: function (a0, a1, a2, a3, a4, a5) {
  if (illFormed(a0)) throw new TypeError('argument 1 of predictPrompt has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a1)) throw new TypeError('argument 2 of predictPrompt has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a2)) throw new TypeError('argument 3 of predictPrompt has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a3)) throw new TypeError('argument 4 of predictPrompt has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a4)) throw new TypeError('argument 5 of predictPrompt has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 6 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2, a3, a4, a5) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["predictPrompt"]
}

// `axesPrompt`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.axesPrompt
const call = native.axesPromptWire
const encode = (a0, a1, a2) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
if (typeof a1 !== 'string') return false
wStr(a1)
if (typeof a2 !== 'string') return false
wStr(a2)
return true
}
const decode = () => {
let t
t = rStr()
return t
}
module.exports.axesPrompt = { ["axesPrompt"]: function (a0, a1, a2) {
  if (illFormed(a0)) throw new TypeError('argument 1 of axesPrompt has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a1)) throw new TypeError('argument 2 of axesPrompt has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a2)) throw new TypeError('argument 3 of axesPrompt has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 3 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["axesPrompt"]
}

// `scanPrompt`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.scanPrompt
const call = native.scanPromptWire
const encode = (a0, a1) => {
at = 0
if (!Array.isArray(a0)) return false
wU8(1)
wU32(a0.length)
for (let i0 = 0; i0 < a0.length; i0++) {
const v0 = a0[i0]
if (typeof v0 !== 'string') return false
wStr(v0)
}
if (!Array.isArray(a1)) return false
wU8(1)
wU32(a1.length)
for (let i0 = 0; i0 < a1.length; i0++) {
const v0 = a1[i0]
if (v0 === null || typeof v0 !== 'object' || Array.isArray(v0) || (Object.getPrototypeOf(v0) !== Object.prototype && Object.getPrototypeOf(v0) !== null)) return false
{
const at1 = at
wU8(0)
let n1 = 0, r1 = 0
for (const k1 in v0) {
switch (k1) {
case "dim": {
wU8(0)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'string') return false
wStr(f1)
break
}
case "pole": {
wU8(1)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'string') return false
wStr(f1)
break
}
case "strength": {
wU8(2)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'number') return false
wF64(f1)
break
}
default: return false
}
if (++n1 > 255) return false
}
if (r1 !== 3) return false
iv.setUint8(at1, n1)
}
}
return true
}
const decode = () => {
let t
t = rStr()
return t
}
module.exports.scanPrompt = { ["scanPrompt"]: function (a0, a1) {
  if (illFormed(a0)) throw new TypeError('argument 1 of scanPrompt has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["scanPrompt"]
}

// `openingPrompt`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.openingPrompt
const call = native.openingPromptWire
const encode = (a0, a1) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
if (typeof a1 !== 'string') return false
wStr(a1)
return true
}
const decode = () => {
let t
t = rStr()
return t
}
module.exports.openingPrompt = { ["openingPrompt"]: function (a0, a1) {
  if (illFormed(a0)) throw new TypeError('argument 1 of openingPrompt has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a1)) throw new TypeError('argument 2 of openingPrompt has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["openingPrompt"]
}

// `normalizePredictions`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.normalizePredictions
const call = native.normalizePredictionsWire
const encode = (a0, a1) => {
at = 0
if (!Array.isArray(a0)) return false
wU8(1)
wU32(a0.length)
for (let i0 = 0; i0 < a0.length; i0++) {
const v0 = a0[i0]
if (v0 === null || typeof v0 !== 'object' || Array.isArray(v0) || (Object.getPrototypeOf(v0) !== Object.prototype && Object.getPrototypeOf(v0) !== null)) return false
{
const at1 = at
wU8(0)
let n1 = 0, r1 = 0
for (const k1 in v0) {
switch (k1) {
case "text": {
wU8(0)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'string') return false
wStr(f1)
break
}
case "p": {
wU8(1)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'number') return false
wF64(f1)
break
}
default: return false
}
if (++n1 > 255) return false
}
if (r1 !== 2) return false
iv.setUint8(at1, n1)
}
}
if (typeof a1 !== 'number') return false
wF64(a1)
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rStr()
o1["text"] = v1
break
}
case 1: {
let v1
v1 = rF64()
o1["p"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.normalizePredictions = { ["normalizePredictions"]: function (a0, a1) {
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["normalizePredictions"]
}

// `normalizeAxes`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.normalizeAxes
const call = native.normalizeAxesWire
const encode = (a0, a1) => {
at = 0
if (!Array.isArray(a0)) return false
wU8(1)
wU32(a0.length)
for (let i0 = 0; i0 < a0.length; i0++) {
const v0 = a0[i0]
if (v0 === null || typeof v0 !== 'object' || Array.isArray(v0) || (Object.getPrototypeOf(v0) !== Object.prototype && Object.getPrototypeOf(v0) !== null)) return false
{
const at1 = at
wU8(0)
let n1 = 0, r1 = 0
for (const k1 in v0) {
switch (k1) {
case "name": {
wU8(0)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'string') return false
wStr(f1)
break
}
case "poles": {
wU8(1)
r1++
const f1 = v0[k1]
if (!Array.isArray(f1)) return false
wU8(1)
wU32(f1.length)
for (let i2 = 0; i2 < f1.length; i2++) {
const v2 = f1[i2]
if (typeof v2 !== 'string') return false
wStr(v2)
}
break
}
default: return false
}
if (++n1 > 255) return false
}
if (r1 !== 2) return false
iv.setUint8(at1, n1)
}
}
if (typeof a1 !== 'string') return false
wStr(a1)
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rStr()
o1["name"] = v1
break
}
case 1: {
let v1
if (rU8() === 0) v1 = null
else {
const n2 = rU32()
const a2 = new Array(n2)
for (let i2 = 0; i2 < n2; i2++) {
let v2
v2 = rStr()
a2[i2] = v2
}
v1 = a2
}
o1["poles"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.normalizeAxes = { ["normalizeAxes"]: function (a0, a1) {
  if (illFormed(a1)) throw new TypeError('argument 2 of normalizeAxes has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["normalizeAxes"]
}

// `sseSplit`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.sseSplit
const call = native.sseSplitWire
const encode = (a0) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
v1 = rStr()
a1[i1] = v1
}
v0 = a1
}
o0["events"] = v0
break
}
case 1: {
let v0
v0 = rStr()
o0["rest"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.sseSplit = { ["sseSplit"]: function (a0) {
  if (illFormed(a0)) throw new TypeError('argument 1 of sseSplit has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 1 && !busy) {
      busy = true
      try {
        if (encode(a0) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["sseSplit"]
}

// `guessSubject`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.guessSubject
const call = native.guessSubjectWire
const encode = (a0, a1) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
if (typeof a1 !== 'string') return false
wStr(a1)
return true
}
const decode = () => {
let t
t = rStr()
return t
}
module.exports.guessSubject = { ["guessSubject"]: function (a0, a1) {
  if (illFormed(a0)) throw new TypeError('argument 1 of guessSubject has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a1)) throw new TypeError('argument 2 of guessSubject has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["guessSubject"]
}

// `guessTopic`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.guessTopic
const call = native.guessTopicWire
const encode = (a0, a1) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
if (typeof a1 !== 'string') return false
wStr(a1)
return true
}
const decode = () => {
let t
t = rStr()
return t
}
module.exports.guessTopic = { ["guessTopic"]: function (a0, a1) {
  if (illFormed(a0)) throw new TypeError('argument 1 of guessTopic has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a1)) throw new TypeError('argument 2 of guessTopic has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 2 && !busy) {
      busy = true
      try {
        if (encode(a0, a1) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["guessTopic"]
}

// `demoContinue`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.demoContinue
const call = native.demoContinueWire
const encode = (a0, a1, a2, a3, a4, a5, a6, a7) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
if (typeof a1 !== 'string') return false
wStr(a1)
if (typeof a2 !== 'string') return false
wStr(a2)
if (typeof a3 !== 'number') return false
wF64(a3)
if (!Array.isArray(a4)) return false
wU8(1)
wU32(a4.length)
for (let i0 = 0; i0 < a4.length; i0++) {
const v0 = a4[i0]
if (v0 === null || typeof v0 !== 'object' || Array.isArray(v0) || (Object.getPrototypeOf(v0) !== Object.prototype && Object.getPrototypeOf(v0) !== null)) return false
{
const at1 = at
wU8(0)
let n1 = 0, r1 = 0
for (const k1 in v0) {
switch (k1) {
case "dim": {
wU8(0)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'string') return false
wStr(f1)
break
}
case "pole": {
wU8(1)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'string') return false
wStr(f1)
break
}
case "strength": {
wU8(2)
r1++
const f1 = v0[k1]
if (typeof f1 !== 'number') return false
wF64(f1)
break
}
default: return false
}
if (++n1 > 255) return false
}
if (r1 !== 3) return false
iv.setUint8(at1, n1)
}
}
if (!Array.isArray(a5)) return false
wU8(1)
wU32(a5.length)
for (let i0 = 0; i0 < a5.length; i0++) {
const v0 = a5[i0]
if (typeof v0 !== 'string') return false
wStr(v0)
}
if (!Array.isArray(a6)) return false
wU8(1)
wU32(a6.length)
for (let i0 = 0; i0 < a6.length; i0++) {
const v0 = a6[i0]
if (typeof v0 !== 'number') return false
wF64(v0)
}
if (typeof a7 !== 'number') return false
wF64(a7)
return true
}
const decode = () => {
let t
{
const o0 = {}
const n0 = rU8()
for (let j0 = 0; j0 < n0; j0++) {
switch (rU8()) {
case 0: {
let v0
v0 = rStr()
o0["text"] = v0
break
}
case 1: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
{
const o2 = {}
const n2 = rU8()
for (let j2 = 0; j2 < n2; j2++) {
switch (rU8()) {
case 0: {
let v2
v2 = rF64()
o2["vec"] = v2
break
}
case 1: {
let v2
v2 = rF64()
o2["sentence"] = v2
break
}
default: {
const k2 = rStr()
put(o2, k2, rDyn())
}
}
}
v1 = o2
}
a1[i1] = v1
}
v0 = a1
}
o0["realized"] = v0
break
}
case 2: {
let v0
if (rU8() === 0) v0 = null
else {
const n1 = rU32()
const a1 = new Array(n1)
for (let i1 = 0; i1 < n1; i1++) {
let v1
v1 = rF64()
a1[i1] = v1
}
v0 = a1
}
o0["recent"] = v0
break
}
default: {
const k0 = rStr()
put(o0, k0, rDyn())
}
}
}
t = o0
}
return t
}
module.exports.demoContinue = { ["demoContinue"]: function (a0, a1, a2, a3, a4, a5, a6, a7) {
  if (illFormed(a0)) throw new TypeError('argument 1 of demoContinue has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a1)) throw new TypeError('argument 2 of demoContinue has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a2)) throw new TypeError('argument 3 of demoContinue has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a5)) throw new TypeError('argument 6 of demoContinue has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 8 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2, a3, a4, a5, a6, a7) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["demoContinue"]
}

// `demoPredict`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.demoPredict
const call = native.demoPredictWire
const encode = (a0, a1, a2, a3, a4, a5) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
if (typeof a1 !== 'string') return false
wStr(a1)
if (typeof a2 !== 'string') return false
wStr(a2)
if (typeof a3 !== 'string') return false
wStr(a3)
if (!Array.isArray(a4)) return false
wU8(1)
wU32(a4.length)
for (let i0 = 0; i0 < a4.length; i0++) {
const v0 = a4[i0]
if (typeof v0 !== 'string') return false
wStr(v0)
}
if (typeof a5 !== 'number') return false
wF64(a5)
return true
}
const decode = () => {
let t
if (rU8() === 0) t = null
else {
const n0 = rU32()
const a0 = new Array(n0)
for (let i0 = 0; i0 < n0; i0++) {
let v0
{
const o1 = {}
const n1 = rU8()
for (let j1 = 0; j1 < n1; j1++) {
switch (rU8()) {
case 0: {
let v1
v1 = rStr()
o1["text"] = v1
break
}
case 1: {
let v1
v1 = rF64()
o1["p"] = v1
break
}
default: {
const k1 = rStr()
put(o1, k1, rDyn())
}
}
}
v0 = o1
}
a0[i0] = v0
}
t = a0
}
return t
}
module.exports.demoPredict = { ["demoPredict"]: function (a0, a1, a2, a3, a4, a5) {
  if (illFormed(a0)) throw new TypeError('argument 1 of demoPredict has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a1)) throw new TypeError('argument 2 of demoPredict has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a2)) throw new TypeError('argument 3 of demoPredict has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a3)) throw new TypeError('argument 4 of demoPredict has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a4)) throw new TypeError('argument 5 of demoPredict has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 6 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2, a3, a4, a5) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["demoPredict"]
}

// `demoOpening`: binary wire; the JSON version handles inputs of other shapes.
{
const json = module.exports.demoOpening
const call = native.demoOpeningWire
const encode = (a0, a1, a2) => {
at = 0
if (typeof a0 !== 'string') return false
wStr(a0)
if (typeof a1 !== 'string') return false
wStr(a1)
if (typeof a2 !== 'number') return false
wF64(a2)
return true
}
const decode = () => {
let t
t = rStr()
return t
}
module.exports.demoOpening = { ["demoOpening"]: function (a0, a1, a2) {
  if (illFormed(a0)) throw new TypeError('argument 1 of demoOpening has a lone surrogate, which a Rust String cannot hold')
  if (illFormed(a1)) throw new TypeError('argument 2 of demoOpening has a lone surrogate, which a Rust String cannot hold')
  try {
    if (arguments.length <= 3 && !busy) {
      busy = true
      try {
        if (encode(a0, a1, a2) && wireCall(call)) return decode()
      } finally {
        busy = false
      }
    }
    return json(...arguments)
  } catch (e) {
    throw jsError(e)
  }
} }["demoOpening"]
}
const guards = {

}
const guardedClasses = {

}
const JS_ERRORS = /^(Error|TypeError|RangeError|SyntaxError|ReferenceError|URIError|EvalError|AggregateError): ([\s\S]*)$/
const jsError = e => {
  const message = typeof e?.message === 'string' ? e.message : ''
  const typed = JS_ERRORS.exec(message)
  if (typed) return typed[1] === 'AggregateError' ? new AggregateError([], typed[2]) : new globalThis[typed[1]](typed[2])
  if (/Expected$/.test(e?.code)) return Object.assign(new TypeError(message), { code: e.code })
  if (message.startsWith('Rust panic:')) e.code = 'RUST_PANIC'
  return e
}
const illFormed = v => typeof v === 'string' ? !v.isWellFormed() : Array.isArray(v) && v.some(illFormed)
const checkLone = (label, strings, a) => {
  for (const i of strings) {
    if (illFormed(a[i])) throw new TypeError(`argument ${i + 1} of ${label} has a lone surrogate, which a Rust String cannot hold`)
  }
}
for (const [name, [isAsync, strings]] of Object.entries(guards)) {
  const f = module.exports[name]
  if (typeof f !== 'function') continue
  const check = a => checkLone(name, strings, a)
  module.exports[name] = isAsync
    ? { [name]: async function (...a) { check(a); try { return await f(...a) } catch (e) { throw jsError(e) } } }[name]
    : { [name]: function (...a) { check(a); try { return f(...a) } catch (e) { throw jsError(e) } } }[name]
}
// Classes: [constructor string arguments, { method: [async, string arguments] }]. The methods are
// guarded on the prototype and `new` through a proxy, so `instanceof` and subclasses still work.
for (const [name, [ctorStrings, methods]] of Object.entries(guardedClasses)) {
  const Native = module.exports[name]
  if (typeof Native !== 'function') continue
  for (const [method, [isAsync, strings]] of Object.entries(methods)) {
    const d = Object.getOwnPropertyDescriptor(Native.prototype, method)
    const f = d?.value
    if (typeof f !== 'function' || !(d.writable || d.configurable)) continue
    const label = `${name}.${method}`
    const value = isAsync
      ? { [method]: async function (...a) { checkLone(label, strings, a); try { return await f.apply(this, a) } catch (e) { throw jsError(e) } } }[method]
      : { [method]: function (...a) { checkLone(label, strings, a); try { return f.apply(this, a) } catch (e) { throw jsError(e) } } }[method]
    Object.defineProperty(Native.prototype, method, { ...d, value })
  }
  const guarded = new Proxy(Native, {
    construct(target, a, newTarget) {
      checkLone(`new ${name}`, ctorStrings, a)
      try { return Reflect.construct(target, a, newTarget === guarded ? target : newTarget) } catch (e) { throw jsError(e) }
    },
  })
  module.exports[name] = guarded
}
const adapterChecks = require(require('node:path').join(__dirname, "../..", "core.guard.ts"))
const checked = {
  "strengthWord": false,
  "clip": false,
  "wrapText": false,
  "platformAxes": false,
  "platformTasks": false,
  "taskHint": false,
  "platformName": false,
  "dialAxes": false,
  "tokenize": false,
  "sentenceRanges": false,
  "stem": false,
  "textAttention": false,
  "modelAttention": false,
  "dimAngle": false,
  "poleAngle": false,
  "pointerAngle": false,
  "dialPick": false,
  "postStats": false,
  "systemPrompt": false,
  "continuePrompt": false,
  "predictPrompt": false,
  "axesPrompt": false,
  "scanPrompt": false,
  "openingPrompt": false,
  "normalizePredictions": false,
  "normalizeAxes": false,
  "sseSplit": false,
  "guessSubject": false,
  "guessTopic": false,
  "demoContinue": false,
  "demoPredict": false,
  "demoOpening": false,
}
for (const [name, isAsync] of Object.entries(checked)) {
  const check = adapterChecks[name]
  const f = module.exports[name]
  if (typeof check !== 'function' || typeof f !== 'function') continue
  module.exports[name] = isAsync
    ? { [name]: async function (...a) { check(...a); return f(...a) } }[name]
    : { [name]: function (...a) { check(...a); return f(...a) } }[name]
}
