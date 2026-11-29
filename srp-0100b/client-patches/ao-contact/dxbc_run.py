"""A small ps_4_0 interpreter over fxc's /dumpbin listing, one numpy lane a pixel.

Enough of shader model 4 for 0.100b's SSAO programs and their filter: the ALU opcodes they use,
sample/sample_l on 2D float textures with the engine's point/linear and clamp/wrap samplers,
constant buffers, the immediate constant buffer (indexed), and structured control flow
(if/else/endif, loop/breakc/endloop, ret) under per-lane masks. Registers hold 32-bit patterns
(uint32), so the integer and bitwise opcodes see what the hardware sees. Anything else raises.
"""
import re

import numpy as np

F32, U32, I32 = np.float32, np.uint32, np.int32
COMP = 'xyzw'


def fbits(a):
    return np.asarray(a, dtype=F32).view(U32)


def ufloat(a):
    return np.asarray(a, dtype=U32).view(F32)


class Program:
    def __init__(self, listing):
        self.bindings = {}      # ('t' | 's' | 'cb', slot) -> name
        in_bindings = False
        for line in listing.splitlines():
            if line.startswith('// Resource Bindings'):
                in_bindings = True
            elif in_bindings and line.startswith('// ') and not line.startswith('// Name') and not line.startswith('// --'):
                parts = line[3:].split()
                if len(parts) >= 5:
                    kind = {'sampler': 's', 'texture': 't', 'cbuffer': 'cb'}.get(parts[1])
                    if kind:
                        self.bindings[(kind, int(parts[-2]))] = parts[0]
            elif in_bindings and line.strip() == '//' and self.bindings:
                in_bindings = False
        body = listing[listing.index('\nps_4_0') + 1:]
        self.icb = None
        m = re.search(r'dcl_immediateConstantBuffer \{(.*?)\}\s*\}', body, re.S)
        if m:
            rows = re.findall(r'\{([^{}]*)\}', m.group(1) + '}')
            self.icb = np.array([[self.literal(v) for v in r.split(',')] for r in rows], dtype=U32)
            body = body[:m.start()] + body[m.end():]
        self.code = []
        for line in body.splitlines():
            line = line.strip()
            if not line or line.startswith('//') or line.startswith('ps_4_0') or line.startswith('dcl_'):
                continue
            op, _, rest = line.partition(' ')
            self.code.append((op, self.split(rest)))

    @staticmethod
    def literal(text):
        text = text.strip()
        if re.fullmatch(r'-?\d+', text):
            return np.array(int(text), dtype=np.int64).astype(U32)
        if text.startswith('0x'):
            return U32(int(text, 16))
        return fbits(F32(float(text)))

    @staticmethod
    def split(rest):
        out, depth, cur = [], 0, ''
        for ch in rest:
            if ch in '([':
                depth += 1
            elif ch in ')]':
                depth -= 1
            if ch == ',' and depth == 0:
                out.append(cur.strip())
                cur = ''
            else:
                cur += ch
        if cur.strip():
            out.append(cur.strip())
        return out


class Sampler:
    def __init__(self, linear, wrap):
        self.linear, self.wrap = linear, wrap


# The engine's samplers by name (register_samplers.cpp of 0.100b).
SAMPLERS = {
    's_position': Sampler(False, False), 's_diffuse': Sampler(False, False), 's_accumulator': Sampler(False, False),
    's_nofilter': Sampler(False, True), 's_linear': Sampler(True, True), 's_base': Sampler(True, True),
    's_normal': Sampler(True, True), 's_material': Sampler(True, True), 's_material1': Sampler(True, False),
    's_rtlinear': Sampler(True, False),
}


def sample(tex, sampler, u, v):
    h, w = tex.shape[:2]

    def index(i, n):
        return np.mod(i, n) if sampler.wrap else np.clip(i, 0, n - 1)
    if not sampler.linear:
        x = index(np.floor(u * w).astype(np.int64), w)
        y = index(np.floor(v * h).astype(np.int64), h)
        return tex[y, x]
    fx, fy = u * w - 0.5, v * h - 0.5
    x0, y0 = np.floor(fx), np.floor(fy)
    ax, ay = (fx - x0)[:, None], (fy - y0)[:, None]
    x0, y0 = x0.astype(np.int64), y0.astype(np.int64)
    x1, y1 = index(x0 + 1, w), index(y0 + 1, h)
    x0, y0 = index(x0, w), index(y0, h)
    top = tex[y0, x0] * (1 - ax) + tex[y0, x1] * ax
    bottom = tex[y1, x0] * (1 - ax) + tex[y1, x1] * ax
    return (top * (1 - ay) + bottom * ay).astype(F32)


class Run:
    """Runs `program` over n lanes. inputs: {v register: (n, 4) float32}; textures and cbuffers by
    binding name ('$Globals' and the like for cbuffers: (rows, 4) float32 or uint32 patterns)."""

    def __init__(self, program, n, inputs, textures, cbuffers):
        self.p, self.n = program, n
        self.r = {}
        self.v = {k: fbits(v) for k, v in inputs.items()}
        self.o = {0: np.zeros((n, 4), U32), 1: np.zeros((n, 4), U32)}
        self.textures, self.cbuffers = textures, {k: np.asarray(v).view(U32) if np.asarray(v).dtype == F32
                                                  else np.asarray(v, U32) for k, v in cbuffers.items()}

    def reg(self, name):
        kind, index = name[0], int(name[1:])
        bank = {'r': self.r, 'v': self.v, 'o': self.o}[kind]
        if index not in bank:
            bank[index] = np.zeros((self.n, 4), U32)
        return bank[index]

    def read(self, text):
        neg, absv = False, False
        if text.startswith('-'):
            neg, text = True, text[1:]
        if text.startswith('|') and text.endswith('|'):
            absv, text = True, text[1:-1]
        if text.startswith('l('):
            vals = [self.p.literal(v) for v in text[2:-1].split(',')]
            vals = vals * 4 if len(vals) == 1 else vals
            value = np.broadcast_to(np.array(vals, dtype=U32), (self.n, 4))
        else:
            m = re.fullmatch(r'(\w+?)(\d*)(?:\[([^\]]+)\])?(?:\.([xyzw]+))?', text)
            if not m:
                raise ValueError(text)
            base, num, idx, swz = m.groups()
            if base == 'cb':
                buf = self.cbuffers[self.p.bindings[('cb', int(num))]]
                value = np.broadcast_to(buf[int(idx)], (self.n, 4))
            elif base == 'icb':
                parts = idx.split('+')
                reg = parts[0].strip()
                i = self.read(reg)[:, 0].astype(np.int64) + int(parts[1])
                value = self.p.icb[i]
            else:
                value = self.reg(base + num)
            if swz:
                swz = swz * 4 if len(swz) == 1 else swz
                value = value[:, [COMP.index(c) for c in swz]]
        if absv or neg:
            f = ufloat(value).copy()
            if absv:
                f = np.abs(f)
            if neg:
                f = -f
            value = fbits(f)
        return value

    def readf(self, text):
        return ufloat(self.read(text))

    def readi(self, text):
        v = self.read(text)
        if text.startswith('-'):    # an integer negate
            v = (-(self.read(text[1:]).view(I32))).view(U32)
        return v

    def write(self, text, value, active, sat=False):
        if text == 'null':
            return
        m = re.fullmatch(r'([ro])(\d+)(?:\.([xyzw]+))?', text)
        reg = self.reg(m.group(1) + m.group(2))
        mask = [COMP.index(c) for c in (m.group(3) or 'xyzw')]
        value = np.asarray(value)
        if sat:
            value = fbits(np.clip(np.nan_to_num(ufloat(value), nan=0.0), 0, 1))
        for k, c in enumerate(mask):
            reg[active, c] = value[active, c if value.shape[1] == 4 else k]

    def execute(self):
        p, n = self.p, self.n
        active = np.ones(n, bool)
        done = np.zeros(n, bool)
        stack = []      # ('if', mask before, cond) | ('loop', pc, mask before)
        pc = 0
        while pc < len(p.code):
            op, args = p.code[pc]
            pc += 1
            sat = op.endswith('_sat')
            base = op[:-4] if sat else op
            a = active & ~done
            if base == 'if_nz' or base == 'if_z':
                cond = self.read(args[0])[:, 0] != 0
                cond = cond if base == 'if_nz' else ~cond
                stack.append(('if', active, cond))
                active = active & cond
                continue
            if base == 'else':
                _, before, cond = stack[-1]
                active = before & ~cond
                continue
            if base == 'endif':
                active = stack.pop()[1]
                continue
            if base == 'loop':
                stack.append(('loop', pc, active))
                continue
            if base == 'breakc_nz' or base == 'breakc_z':
                assert stack[-1][0] == 'loop', 'a break inside an if'
                cond = self.read(args[0])[:, 0] != 0
                cond = cond if base == 'breakc_nz' else ~cond
                active = active & ~cond
                continue
            if base == 'endloop':
                _, start, before = stack[-1]
                if (active & ~done).any():
                    pc = start
                else:
                    stack.pop()
                    active = before
                continue
            if base == 'ret':
                done |= a
                if not stack:
                    break
                continue
            if not a.any():
                continue
            f = self.readf
            if base == 'mov':
                self.write(args[0], self.read(args[1]), a, sat)
            elif base in ('add', 'mul', 'div', 'max', 'min'):
                x, y = f(args[1]), f(args[2])
                with np.errstate(all='ignore'):
                    r = {'add': x + y, 'mul': x * y, 'div': x / y, 'max': np.fmax(x, y), 'min': np.fmin(x, y)}[base]
                self.write(args[0], fbits(r), a, sat)
            elif base == 'mad':
                self.write(args[0], fbits(f(args[1]) * f(args[2]) + f(args[3])), a, sat)
            elif base in ('dp2', 'dp3', 'dp4'):
                k = int(base[2])
                r = (f(args[1])[:, :k] * f(args[2])[:, :k]).sum(1, dtype=F32)
                self.write(args[0], fbits(np.repeat(r[:, None], 4, 1)), a, sat)
            elif base in ('exp', 'log', 'sqrt', 'rsq', 'frc', 'round_ni', 'round_pi', 'round_z', 'round_ne'):
                x = f(args[1])
                with np.errstate(all='ignore'):
                    r = {'exp': np.exp2, 'log': np.log2, 'sqrt': np.sqrt, 'rsq': lambda v: 1 / np.sqrt(v),
                         'frc': lambda v: v - np.floor(v), 'round_ni': np.floor, 'round_pi': np.ceil,
                         'round_z': np.trunc, 'round_ne': np.rint}[base](x)
                self.write(args[0], fbits(r.astype(F32)), a, sat)
            elif base == 'sincos':
                x = f(args[2])
                self.write(args[0], fbits(np.sin(x).astype(F32)), a)
                self.write(args[1], fbits(np.cos(x).astype(F32)), a)
            elif base in ('lt', 'ge', 'eq', 'ne'):
                x, y = f(args[1]), f(args[2])
                r = {'lt': x < y, 'ge': x >= y, 'eq': x == y, 'ne': x != y}[base]
                self.write(args[0], np.where(r, U32(0xFFFFFFFF), U32(0)), a)
            elif base in ('ige', 'ilt', 'ieq', 'ine'):
                x, y = self.readi(args[1]).view(I32), self.readi(args[2]).view(I32)
                r = {'ige': x >= y, 'ilt': x < y, 'ieq': x == y, 'ine': x != y}[base]
                self.write(args[0], np.where(r, U32(0xFFFFFFFF), U32(0)), a)
            elif base in ('iadd', 'imul'):
                x, y = self.readi(args[1]).view(I32), self.readi(args[2]).view(I32)
                self.write(args[0], (x + y if base == 'iadd' else x * y).view(U32), a)
            elif base == 'imad':
                x, y, z = (self.readi(t).view(I32) for t in args[1:4])
                self.write(args[0], (x * y + z).view(U32), a)
            elif base in ('or', 'and', 'xor'):
                x, y = self.read(args[1]), self.read(args[2])
                self.write(args[0], {'or': x | y, 'and': x & y, 'xor': x ^ y}[base], a)
            elif base == 'movc':
                c = self.read(args[1]) != 0
                self.write(args[0], np.where(c, self.read(args[2]), self.read(args[3])), a, sat)
            elif base == 'ftou':
                x = np.clip(np.nan_to_num(f(args[1])), 0, 4294967295)
                self.write(args[0], x.astype(np.uint64).astype(U32), a)
            elif base == 'utof':
                self.write(args[0], fbits(self.read(args[1]).astype(F32)), a)
            elif base == 'udiv':
                x, y = self.read(args[2]).astype(np.uint64), self.read(args[3]).astype(np.uint64)
                self.write(args[0], (x // y).astype(U32), a)
                self.write(args[1], (x % y).astype(U32), a)
            elif base in ('sample', 'sample_l'):
                uv = f(args[1])
                m = re.fullmatch(r't(\d+)\.([xyzw]{4})', args[2])
                tex = self.textures[p.bindings[('t', int(m.group(1)))]]
                smp = SAMPLERS[p.bindings[('s', int(args[3][1:]))]]
                texel = sample(tex, smp, uv[a, 0], uv[a, 1])
                full = np.zeros((n, 4), F32)
                full[a] = texel
                full = full[:, [COMP.index(c) for c in m.group(2)]]
                self.write(args[0], fbits(full), a)
            else:
                raise NotImplementedError(op)
        return {k: ufloat(v) for k, v in self.o.items()}
