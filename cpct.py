import sys
import os
import re
import subprocess
import tempfile

VERSION = "0.2"


class CPError(Exception):
    def __init__(self, msg, line=None):
        super().__init__(msg)
        self.msg = msg
        self.line = line
        self.file = None


ESC = {
    'n': '\n', 't': '\t', 'r': '\r', '0': '\0', '\\': '\\',
    '"': '"', "'": "'", '$': '$', '%': '%'
}


def unescape(s):
    return re.sub(r'\\(.)', lambda m: ESC.get(m.group(1), m.group(0)), s, flags=re.S)


OPS3 = ('<<=', '>>=')
OPS2 = (
    '->', '==', '!=', '<=', '>=', '&&', '||', '<<', '>>', '++', '--',
    '+=', '-=', '*=', '/=', '%=', '^=', '&=', '|='
)
OPS1 = set('+-*/%=<>!&|^~?:;,.(){}[]@')
NUM = re.compile(r'0[xX][0-9a-fA-F]+|\d+\.\d+|\d+')
IDENT = re.compile(r'[^\W\d]\w*')


def lex(src, line=1):
    toks = []
    i = 0
    n = len(src)
    while i < n:
        c = src[i]
        if c == '\n':
            line += 1
            i += 1
        elif c in ' \t\r':
            i += 1
        elif src.startswith('//', i):
            j = src.find('\n', i)
            i = n if j < 0 else j
        elif src.startswith('/*', i):
            j = src.find('*/', i + 2)
            if j < 0:
                raise CPError('unterminated block comment', line)
            line += src.count('\n', i, j)
            i = j + 2
        elif c == '#':
            j = src.find('\n', i)
            j = n if j < 0 else j
            m = re.match(r'#\s*include\s*[<"]([^>"]+)[>"]', src[i:j])
            if not m:
                raise CPError('invalid preprocessor directive', line)
            toks.append(('inc', m.group(1).strip(), line))
            i = j
        elif src.startswith('@c', i) and (i + 2 == n or not src[i + 2].isalnum()):
            k = i + 2
            while k < n and src[k] in ' \t\r\n':
                if src[k] == '\n':
                    line += 1
                k += 1
            if k >= n or src[k] != '{':
                raise CPError('expected { after @c', line)
            depth = 1
            k += 1
            start = k
            while k < n and depth > 0:
                if src[k] == '\n':
                    line += 1
                elif src[k] == '{':
                    depth += 1
                elif src[k] == '}':
                    depth -= 1
                k += 1
            if depth != 0:
                raise CPError('unterminated @c block', line)
            toks.append(('rawc', src[start:k - 1], line))
            i = k
        elif src.startswith('%"', i):
            j = src.find('"%', i + 2)
            if j < 0:
                raise CPError('unterminated interpolated string %"..."%', line)
            toks.append(('istr', src[i + 2:j], line))
            line += src.count('\n', i, j)
            i = j + 2
        elif src.startswith('c"', i):
            j = i + 2
            while j < n and src[j] != '"':
                if src[j] == '\\' and j + 1 < n:
                    j += 2
                elif src[j] == '\n':
                    raise CPError('unterminated c-string', line)
                else:
                    j += 1
            if j >= n:
                raise CPError('unterminated c-string', line)
            toks.append(('cexpr', unescape(src[i + 2:j]), line))
            i = j + 1
        elif c == '"':
            j = i + 1
            while j < n and src[j] != '"':
                if src[j] == '\\' and j + 1 < n:
                    j += 2
                elif src[j] == '\n':
                    raise CPError('unterminated string literal', line)
                else:
                    j += 1
            if j >= n:
                raise CPError('unterminated string literal', line)
            toks.append(('str', unescape(src[i + 1:j]), line))
            i = j + 1
        elif c.isdigit():
            m = NUM.match(src, i)
            t = m.group(0)
            if t[:2] in ('0x', '0X'):
                v = int(t, 16)
            elif '.' in t:
                v = float(t)
            else:
                v = int(t)
            toks.append(('num', v, line))
            i = m.end()
        else:
            m = IDENT.match(src, i)
            if m:
                toks.append(('id', m.group(0), line))
                i = m.end()
            elif src[i:i + 3] in OPS3:
                toks.append(('op', src[i:i + 3], line))
                i += 3
            elif src[i:i + 2] in OPS2:
                toks.append(('op', src[i:i + 2], line))
                i += 2
            elif c in OPS1:
                toks.append(('op', c, line))
                i += 1
            else:
                raise CPError("unexpected character '%s'" % c, line)
    toks.append(('eof', '', line))
    return toks


class N:
    def __init__(self, kind, line, **kw):
        self.kind = kind
        self.line = line
        for k, v in kw.items():
            setattr(self, k, v)


MODS = {'public', 'private', 'protected', 'static', 'final'}
BASE_TYPES = {'int', 'float', 'double', 'text', 'bool', 'void', 'var'}
KEYWORDS = MODS | BASE_TYPES | {
    'namespace', 'class', 'numerate', 'new', 'this', 'if', 'else',
    'while', 'for', 'return', 'break', 'continue', 'true', 'false', 'null', 'Class'
}
ASSIGN_OPS = {'=', '+=', '-=', '*=', '/=', '%=', '^=', '&=', '|=', '<<=', '>>='}


class Parser:
    def __init__(self, toks):
        self.t = toks
        self.p = 0

    def cur(self):
        return self.t[self.p]

    def at(self, kind, val=None):
        k, v, _ = self.t[self.p]
        return k == kind and (val is None or v == val)

    def eat(self, kind=None, val=None):
        tok = self.t[self.p]
        if kind and tok[0] != kind:
            raise CPError("expected %s, got '%s'" % (kind, tok[1]), tok[2])
        if val is not None and tok[1] != val:
            raise CPError("expected '%s', got '%s'" % (val, tok[1]), tok[2])
        self.p += 1
        return tok

    def maybe(self, kind, val=None):
        if self.at(kind, val):
            return self.eat()
        return None

    def program(self):
        items = []
        while not self.at('eof'):
            items.append(self.top_item())
        return items

    def top_item(self):
        if self.at('inc'):
            tok = self.eat()
            return N('inc', tok[2], name=tok[1])
        if self.at('rawc'):
            tok = self.eat()
            return N('rawc', tok[2], code=tok[1])
        if self.at('id', 'namespace'):
            return self.namespace_decl()
        return self.member_or_decl(True)

    def namespace_decl(self):
        line = self.eat('id', 'namespace')[2]
        self.eat('op', '(')
        parts = [self.eat('id')[1]]
        while self.maybe('op', '.'):
            parts.append(self.eat('id')[1])
        self.eat('op', ')')
        self.eat('op', '{')
        items = []
        while not self.at('op', '}'):
            items.append(self.member_or_decl(True))
        self.eat('op', '}')
        return N('ns', line, parts=parts, items=items)

    def modifiers(self):
        mods = set()
        while self.at('id') and self.cur()[1] in MODS:
            mods.add(self.eat()[1])
        return mods

    def member_or_decl(self, top=False):
        if self.at('rawc'):
            tok = self.eat()
            return N('rawc', tok[2], code=tok[1])
        mods = self.modifiers()
        if self.at('id', 'class'):
            return self.class_decl(mods)
        if self.at('id', 'numerate'):
            return self.numerate_decl(mods)
        ty = self.type_spec()
        name = self.eat('id')[1]
        line = self.t[self.p - 1][2]
        if self.at('op', '('):
            return self.func_decl(mods, ty, name, line)
        init = None
        if self.maybe('op', '='):
            init = self.expr()
        self.eat('op', ';')
        return N('vardecl', line, mods=mods, ty=ty, name=name, init=init)

    def numerate_decl(self, mods):
        line = self.eat('id', 'numerate')[2]
        name = self.eat('id')[1]
        self.eat('op', '{')
        entries = []
        while not self.at('op', '}'):
            ename = self.eat('id')[1]
            eval_expr = None
            if self.maybe('op', '='):
                eval_expr = self.expr()
            entries.append((ename, eval_expr))
            if not self.maybe('op', ','):
                break
        self.eat('op', '}')
        return N('numerate', line, mods=mods, name=name, entries=entries)

    def class_decl(self, mods):
        line = self.eat('id', 'class')[2]
        name = self.eat('id')[1]
        bparams = self.param_list('[', ']') if self.at('op', '[') else []
        pparams = self.param_list('(', ')') if self.at('op', '(') else []
        gparams = self.generic_params() if self.at('op', '<') else []
        self.eat('op', '{')
        members = []
        while not self.at('op', '}'):
            members.append(self.member_or_decl(False))
        self.eat('op', '}')
        return N('class', line, mods=mods, name=name,
                 bparams=bparams, pparams=pparams, gparams=gparams, members=members)

    def generic_params(self):
        self.eat('op', '<')
        out = []
        if not self.at('op', '>'):
            while True:
                if self.maybe('id', 'Class'):
                    out.append(self.eat('id')[1])
                else:
                    out.append(self.eat('id')[1])
                if not self.maybe('op', ','):
                    break
        self.eat('op', '>')
        return out

    def param_list(self, op, cl):
        self.eat('op', op)
        out = []
        if not self.at('op', cl):
            while True:
                ty = self.type_spec()
                nm = self.eat('id')[1]
                out.append((ty, nm))
                if not self.maybe('op', ','):
                    break
        self.eat('op', cl)
        return out

    def arrow_params(self):
        out = []
        while True:
            ty = self.type_spec()
            self.eat('op', ':')
            nm = self.eat('id')[1]
            out.append((ty, nm))
            if not self.maybe('op', ','):
                break
        return out

    def func_decl(self, mods, ret, name, line):
        params = self.param_list('(', ')')
        arrow = []
        if self.maybe('op', '->'):
            arrow = self.arrow_params()
        body = self.block()
        return N('func', line, mods=mods, ret=ret, name=name,
                 params=params, arrow=arrow, body=body)

    def is_type_start(self):
        if self.at('id'):
            v = self.cur()[1]
            if v in BASE_TYPES:
                return True
            if v in KEYWORDS:
                return False
            save = self.p
            try:
                self.type_spec()
                ok = self.at('id') and self.cur()[1] not in KEYWORDS
            except CPError:
                ok = False
            self.p = save
            return ok
        return False

    def type_spec(self):
        line = self.cur()[2]
        parts = [self.eat('id')[1]]
        while self.maybe('op', '.'):
            parts.append(self.eat('id')[1])
        base = '.'.join(parts)
        limits = None
        if self.at('op', '('):
            self.eat('op', '(')
            limits = []
            if not self.at('op', ')'):
                while True:
                    if self.maybe('id', 'null'):
                        limits.append(None)
                    else:
                        limits.append(self.expr())
                    if not self.maybe('op', ','):
                        break
            self.eat('op', ')')
            if base in ('bool',) or base not in BASE_TYPES:
                raise CPError("type '%s' does not accept value limits" % base, line)
        arr = None
        if self.at('op', '['):
            self.eat('op', '[')
            if self.at('op', ']'):
                arr = -1
            else:
                arr = self.expr()
            self.eat('op', ']')
        gargs = []
        if self.at('op', '<'):
            save = self.p
            try:
                self.eat('op', '<')
                while not self.at('op', '>'):
                    gargs.append(self.type_spec())
                    if not self.maybe('op', ','):
                        break
                self.eat('op', '>')
            except CPError:
                self.p = save
                gargs = []
        return N('type', line, base=base, limits=limits, arr=arr, gargs=gargs)

    def block(self):
        line = self.eat('op', '{')[2]
        stmts = []
        while not self.at('op', '}'):
            stmts.append(self.stmt())
        self.eat('op', '}')
        return N('block', line, stmts=stmts)

    def stmt(self):
        if self.at('rawc'):
            tok = self.eat()
            return N('rawc', tok[2], code=tok[1])
        if self.at('op', '{'):
            return self.block()
        if self.at('id', 'if'):
            return self.if_stmt()
        if self.at('id', 'while'):
            return self.while_stmt()
        if self.at('id', 'for'):
            return self.for_stmt()
        if self.at('id', 'return'):
            line = self.eat()[2]
            e = None if self.at('op', ';') else self.expr()
            self.eat('op', ';')
            return N('return', line, e=e)
        if self.at('id', 'break'):
            line = self.eat()[2]
            self.eat('op', ';')
            return N('break', line)
        if self.at('id', 'continue'):
            line = self.eat()[2]
            self.eat('op', ';')
            return N('continue', line)
        if self.is_type_start():
            ty = self.type_spec()
            name = self.eat('id')[1]
            init = self.expr() if self.maybe('op', '=') else None
            self.eat('op', ';')
            return N('vardecl', ty.line, mods=set(), ty=ty, name=name, init=init)
        e = self.expr()
        self.eat('op', ';')
        return N('exprstmt', e.line, e=e)

    def if_stmt(self):
        line = self.eat('id', 'if')[2]
        self.eat('op', '(')
        cond = self.expr()
        self.eat('op', ')')
        then = self.stmt()
        els = self.stmt() if self.maybe('id', 'else') else None
        return N('if', line, cond=cond, then=then, els=els)

    def while_stmt(self):
        line = self.eat('id', 'while')[2]
        self.eat('op', '(')
        cond = self.expr()
        self.eat('op', ')')
        body = self.stmt()
        return N('while', line, cond=cond, body=body)

    def for_stmt(self):
        line = self.eat('id', 'for')[2]
        self.eat('op', '(')
        if self.is_type_start():
            ty = self.type_spec()
            nm = self.eat('id')[1]
            if self.maybe('op', ':'):
                it = self.expr()
                self.eat('op', ')')
                body = self.stmt()
                return N('foreach', line, ty=ty, name=nm, it=it, body=body)
            init_e = self.expr() if self.maybe('op', '=') else None
            init = N('vardecl', ty.line, mods=set(), ty=ty, name=nm, init=init_e)
            self.eat('op', ';')
        else:
            init = None if self.at('op', ';') else N('exprstmt', self.cur()[2], e=self.expr())
            self.eat('op', ';')
        cond = None if self.at('op', ';') else self.expr()
        self.eat('op', ';')
        step = None if self.at('op', ')') else self.expr()
        self.eat('op', ')')
        body = self.stmt()
        return N('for', line, init=init, cond=cond, step=step, body=body)

    def expr(self):
        return self.assign()

    def assign(self):
        left = self.ternary()
        if self.at('op') and self.cur()[1] in ASSIGN_OPS:
            op = self.eat()[1]
            right = self.assign()
            return N('assign', left.line, op=op, left=left, right=right)
        return left

    def ternary(self):
        c = self.lor()
        if self.maybe('op', '?'):
            t = self.expr()
            self.eat('op', ':')
            f = self.ternary()
            return N('tern', c.line, c=c, t=t, f=f)
        return c

    def lor(self):
        e = self.land()
        while self.maybe('op', '||'):
            e = N('bin', e.line, op='||', l=e, r=self.land())
        return e

    def land(self):
        e = self.bor()
        while self.maybe('op', '&&'):
            e = N('bin', e.line, op='&&', l=e, r=self.bor())
        return e

    def bor(self):
        e = self.bxor()
        while self.maybe('op', '|'):
            e = N('bin', e.line, op='|', l=e, r=self.bxor())
        return e

    def bxor(self):
        e = self.band()
        while self.maybe('op', '^'):
            e = N('bin', e.line, op='^', l=e, r=self.band())
        return e

    def band(self):
        e = self.eq()
        while self.maybe('op', '&'):
            e = N('bin', e.line, op='&', l=e, r=self.eq())
        return e

    def eq(self):
        e = self.rel()
        while self.at('op') and self.cur()[1] in ('==', '!='):
            op = self.eat()[1]
            e = N('bin', e.line, op=op, l=e, r=self.rel())
        return e

    def rel(self):
        e = self.shift()
        while self.at('op') and self.cur()[1] in ('<', '>', '<=', '>='):
            op = self.eat()[1]
            e = N('bin', e.line, op=op, l=e, r=self.shift())
        return e

    def shift(self):
        e = self.add()
        while self.at('op') and self.cur()[1] in ('<<', '>>'):
            op = self.eat()[1]
            e = N('bin', e.line, op=op, l=e, r=self.add())
        return e

    def add(self):
        e = self.mul()
        while self.at('op') and self.cur()[1] in ('+', '-'):
            op = self.eat()[1]
            e = N('bin', e.line, op=op, l=e, r=self.mul())
        return e

    def mul(self):
        e = self.unary()
        while self.at('op') and self.cur()[1] in ('*', '/', '%'):
            op = self.eat()[1]
            e = N('bin', e.line, op=op, l=e, r=self.unary())
        return e

    def unary(self):
        if self.at('op') and self.cur()[1] in ('!', '-', '+', '~', '++', '--', '&', '*'):
            tok = self.eat()
            return N('un', tok[2], op=tok[1], e=self.unary())
        return self.postfix()

    def postfix(self):
        e = self.primary()
        while True:
            if self.maybe('op', '.'):
                nm = self.eat('id')[1]
                e = N('attr', e.line, obj=e, name=nm)
            elif self.at('op', '('):
                args = self.arg_list('(', ')')
                e = N('call', e.line, fn=e, args=args)
            elif self.at('op', '['):
                self.eat('op', '[')
                idx = self.expr()
                self.eat('op', ']')
                e = N('index', e.line, obj=e, idx=idx)
            elif self.maybe('op', '->'):
                data = self.arg_list('[', ']')
                trig = None
                if self.maybe('op', '.'):
                    nm = self.eat('id')[1]
                    self.eat('op', '(')
                    self.eat('op', ')')
                    trig = nm
                e = N('arrow', e.line, target=e, data=data, trig=trig)
            elif self.at('op') and self.cur()[1] in ('++', '--'):
                op = self.eat()[1]
                e = N('post', e.line, op=op, e=e)
            else:
                break
        return e

    def arg_list(self, op, cl):
        self.eat('op', op)
        out = []
        if not self.at('op', cl):
            while True:
                out.append(self.expr())
                if not self.maybe('op', ','):
                    break
        self.eat('op', cl)
        return out

    def primary(self):
        tok = self.cur()
        if tok[0] == 'num':
            self.eat()
            return N('num', tok[2], val=tok[1])
        if tok[0] == 'str':
            self.eat()
            return N('str', tok[2], val=tok[1])
        if tok[0] == 'istr':
            self.eat()
            return N('istr', tok[2], raw=tok[1])
        if tok[0] == 'cexpr':
            self.eat()
            return N('cexpr', tok[2], code=tok[1])
        if tok[0] == 'id':
            if tok[1] == 'true':
                self.eat()
                return N('bool', tok[2], val=True)
            if tok[1] == 'false':
                self.eat()
                return N('bool', tok[2], val=False)
            if tok[1] == 'null':
                self.eat()
                return N('null', tok[2])
            if tok[1] == 'this':
                self.eat()
                return N('this', tok[2])
            if tok[1] == 'new':
                return self.new_expr()
            self.eat()
            return N('id', tok[2], name=tok[1])
        if tok[0] == 'op' and tok[1] == '[':
            arr = self.arg_list('[', ']')
            return N('list', tok[2], items=arr)
        if tok[0] == 'op' and tok[1] == '(':
            if self.p + 2 < len(self.t) and self.t[self.p + 1][1] == ')' and self.t[self.p + 2][1] == '{':
                self.eat('op', '(')
                self.eat('op', ')')
                body = self.block()
                return N('lambda', tok[2], body=body)
            self.eat('op', '(')
            e = self.expr()
            self.eat('op', ')')
            return e
        raise CPError("unexpected token '%s'" % tok[1], tok[2])

    def new_expr(self):
        line = self.eat('id', 'new')[2]
        parts = [self.eat('id')[1]]
        while self.maybe('op', '.'):
            parts.append(self.eat('id')[1])
        name = '.'.join(parts)
        bargs = self.arg_list('[', ']') if self.at('op', '[') else []
        pargs = self.arg_list('(', ')') if self.at('op', '(') else []
        gargs = []
        if self.at('op', '<'):
            self.eat('op', '<')
            if not self.at('op', '>'):
                while True:
                    gargs.append(self.type_spec())
                    if not self.maybe('op', ','):
                        break
            self.eat('op', '>')
        return N('new', line, name=name, bargs=bargs, pargs=pargs, gargs=gargs)


CPP_RUNTIME = r'''
#include <iostream>
#include <fstream>
#include <sstream>
#include <string>
#include <vector>
#include <cmath>
#include <cstdlib>
#include <ctime>
#include <random>
#include <chrono>
#include <thread>
#include <memory>
#include <functional>
#include <stdexcept>
#include <algorithm>
#include <cctype>

template <typename T>
struct CpList {
    std::vector<T> data;
    long long max_len = -1;

    CpList() = default;
    CpList(std::initializer_list<T> init) : data(init) {}
    CpList(const std::vector<T>& v, long long ml = -1) : data(v), max_len(ml) {
        if (max_len >= 0 && (long long)data.size() > max_len) {
            throw std::runtime_error("array limit exceeded");
        }
    }

    long long length() const { return (long long)data.size(); }

    void add(const T& val) {
        if (max_len >= 0 && (long long)data.size() >= max_len) {
            throw std::runtime_error("array limit exceeded");
        }
        data.push_back(val);
    }

    T& operator[](long long i) {
        if (i < 0 || i >= (long long)data.size()) {
            throw std::runtime_error("array index out of range");
        }
        return data[(size_t)i];
    }

    const T& operator[](long long i) const {
        if (i < 0 || i >= (long long)data.size()) {
            throw std::runtime_error("array index out of range");
        }
        return data[(size_t)i];
    }

    auto begin() { return data.begin(); }
    auto end() { return data.end(); }
    auto begin() const { return data.begin(); }
    auto end() const { return data.end(); }
};

inline std::string cp_fmt(const std::string& v) { return v; }
inline std::string cp_fmt(const char* v) { return v ? std::string(v) : ""; }
inline std::string cp_fmt(bool v) { return v ? "true" : "false"; }
inline std::string cp_fmt(int v) { return std::to_string(v); }
inline std::string cp_fmt(long v) { return std::to_string(v); }
inline std::string cp_fmt(long long v) { return std::to_string(v); }
inline std::string cp_fmt(unsigned long v) { return std::to_string(v); }
inline std::string cp_fmt(unsigned long long v) { return std::to_string(v); }
inline std::string cp_fmt(double v) {
    std::ostringstream oss;
    oss << v;
    return oss.str();
}
template <typename T>
inline std::string cp_fmt(const CpList<T>& lst) {
    std::string out = "[";
    for (size_t i = 0; i < lst.data.size(); ++i) {
        if (i > 0) out += ", ";
        out += cp_fmt(lst.data[i]);
    }
    out += "]";
    return out;
}

inline long long cp_check_int(long long v, long long max_chars, bool has_max, long long max_v, bool has_min, long long min_v, const char* name, const char* file, int line) {
    if (max_chars >= 0 && (long long)std::to_string(v).size() > max_chars) {
        throw std::runtime_error(std::string(file) + ":" + std::to_string(line) + ": error: " + name + " exceeds max character limit");
    }
    if (has_max && v > max_v) {
        throw std::runtime_error(std::string(file) + ":" + std::to_string(line) + ": error: " + name + " exceeds max value limit");
    }
    if (has_min && v < min_v) {
        throw std::runtime_error(std::string(file) + ":" + std::to_string(line) + ": error: " + name + " is below min value limit");
    }
    return v;
}

inline double cp_check_float(double v, long long max_chars, bool has_max, double max_v, bool has_min, double min_v, const char* name, const char* file, int line) {
    if (max_chars >= 0 && (long long)cp_fmt(v).size() > max_chars) {
        throw std::runtime_error(std::string(file) + ":" + std::to_string(line) + ": error: " + name + " exceeds max character limit");
    }
    if (has_max && v > max_v) {
        throw std::runtime_error(std::string(file) + ":" + std::to_string(line) + ": error: " + name + " exceeds max value limit");
    }
    if (has_min && v < min_v) {
        throw std::runtime_error(std::string(file) + ":" + std::to_string(line) + ": error: " + name + " is below min value limit");
    }
    return v;
}

inline std::string cp_check_text(const std::string& v, long long max_chars, const char* name, const char* file, int line) {
    if (max_chars >= 0 && (long long)v.size() > max_chars) {
        throw std::runtime_error(std::string(file) + ":" + std::to_string(line) + ": error: " + name + " exceeds max character limit");
    }
    return v;
}

template <typename R>
struct CpArrow {
    std::function<R()> get_fn;
    std::function<void()> exec_fn;
    bool has_get = false;
    bool has_exec = false;

    void enter(const std::string& kind, std::function<R()> fn) {
        if (kind == "get") { get_fn = fn; has_get = true; }
    }
    void enter(const std::string& kind, std::function<void()> fn) {
        if (kind == "execute") { exec_fn = fn; has_exec = true; }
    }
    R get() {
        if (!has_get) throw std::runtime_error("no get handler registered");
        return get_fn();
    }
    void execute() {
        if (has_exec) exec_fn();
    }
};

template <>
struct CpArrow<void> {
    std::function<void()> exec_fn;
    bool has_exec = false;
    void enter(const std::string& kind, std::function<void()> fn) {
        if (kind == "execute") { exec_fn = fn; has_exec = true; }
    }
    void get() {
        throw std::runtime_error("cannot call get() on void function");
    }
    void execute() {
        if (has_exec) exec_fn();
    }
};

namespace cp_std {
    inline std::mt19937_64& rng() {
        static std::mt19937_64 g((unsigned long long)std::chrono::high_resolution_clock::now().time_since_epoch().count());
        return g;
    }

    inline void println(const std::vector<std::string>& items) {
        for (size_t i = 0; i < items.size(); ++i) {
            if (i > 0) std::cout << " ";
            std::cout << items[i];
        }
        std::cout << "\n";
    }

    inline void print(const std::vector<std::string>& items) {
        for (size_t i = 0; i < items.size(); ++i) {
            if (i > 0) std::cout << " ";
            std::cout << items[i];
        }
        std::cout.flush();
    }

    inline std::string readLine(const std::string& prompt = "") {
        if (!prompt.empty()) {
            std::cout << prompt;
            std::cout.flush();
        }
        std::string line;
        std::getline(std::cin, line);
        return line;
    }

    namespace random {
        inline void setSeed(long long s) { rng().seed((unsigned long long)s); }
        inline long long integer(long long a, long long b) {
            if (a > b) throw std::runtime_error("random.integer min > max");
            std::uniform_int_distribution<long long> d(a, b);
            return d(rng());
        }
        inline double decimal(double a, double b) {
            if (a > b) throw std::runtime_error("random.decimal min > max");
            std::uniform_real_distribution<double> d(a, b);
            return d(rng());
        }
    }

    namespace math {
        constexpr double PI = 3.14159265358979323846;
        constexpr double E = 2.71828182845904523536;
        inline double sqrt(double x) { return std::sqrt(x); }
        inline double abs(double x) { return std::abs(x); }
        inline double pow(double a, double b) { return std::pow(a, b); }
        inline long long floor(double x) { return (long long)std::floor(x); }
        inline long long ceil(double x) { return (long long)std::ceil(x); }
        inline long long round(double x) { return (long long)std::llround(x); }
        inline double sin(double x) { return std::sin(x); }
        inline double cos(double x) { return std::cos(x); }
        inline double tan(double x) { return std::tan(x); }
        inline double min(double a, double b) { return a < b ? a : b; }
        inline double max(double a, double b) { return a > b ? a : b; }
        inline double clamp(double v, double lo, double hi) { return v < lo ? lo : (v > hi ? hi : v); }
    }

    inline std::string toText(const std::string& s) { return s; }
    template <typename T>
    inline std::string toText(const T& v) { return cp_fmt(v); }
    inline long long toInt(const std::string& s) { return std::stoll(s); }
    inline long long toInt(double d) { return (long long)d; }
    inline long long toInt(long long i) { return i; }
    inline double toFloat(const std::string& s) { return std::stod(s); }
    inline double toFloat(long long i) { return (double)i; }
    inline double toFloat(double d) { return d; }

    inline void sleep(long long ms) {
        std::this_thread::sleep_for(std::chrono::milliseconds(ms));
    }
    inline void exit(long long code) { std::exit((int)code); }
    inline long long timeMs() {
        return std::chrono::duration_cast<std::chrono::milliseconds>(
            std::chrono::steady_clock::now().time_since_epoch()
        ).count();
    }

    namespace text {
        inline long long length(const std::string& s) { return (long long)s.size(); }
        inline std::string upper(std::string s) {
            for (auto& c : s) c = (char)std::toupper((unsigned char)c);
            return s;
        }
        inline std::string lower(std::string s) {
            for (auto& c : s) c = (char)std::tolower((unsigned char)c);
            return s;
        }
        inline std::string trim(const std::string& s) {
            size_t a = s.find_first_not_of(" \t\r\n");
            if (a == std::string::npos) return "";
            size_t b = s.find_last_not_of(" \t\r\n");
            return s.substr(a, b - a + 1);
        }
        inline bool contains(const std::string& s, const std::string& sub) {
            return s.find(sub) != std::string::npos;
        }
        inline long long indexOf(const std::string& s, const std::string& sub) {
            size_t p = s.find(sub);
            return p == std::string::npos ? -1 : (long long)p;
        }
        inline bool startsWith(const std::string& s, const std::string& p) {
            return s.size() >= p.size() && s.compare(0, p.size(), p) == 0;
        }
        inline bool endsWith(const std::string& s, const std::string& p) {
            return s.size() >= p.size() && s.compare(s.size() - p.size(), p.size(), p) == 0;
        }
        inline std::string substring(const std::string& s, long long start, long long len = -1) {
            if (start < 0) start = 0;
            if ((size_t)start >= s.size()) return "";
            if (len < 0) return s.substr((size_t)start);
            return s.substr((size_t)start, (size_t)len);
        }
        inline std::string replace(std::string s, const std::string& from, const std::string& to) {
            if (from.empty()) return s;
            size_t pos = 0;
            while ((pos = s.find(from, pos)) != std::string::npos) {
                s.replace(pos, from.size(), to);
                pos += to.size();
            }
            return s;
        }
        inline CpList<std::string> split(const std::string& s, const std::string& delim) {
            CpList<std::string> out;
            if (delim.empty()) {
                for (char c : s) out.add(std::string(1, c));
                return out;
            }
            size_t start = 0, end;
            while ((end = s.find(delim, start)) != std::string::npos) {
                out.add(s.substr(start, end - start));
                start = end + delim.size();
            }
            out.add(s.substr(start));
            return out;
        }
    }

    namespace file {
        inline std::string read(const std::string& path) {
            std::ifstream f(path, std::ios::binary);
            if (!f) throw std::runtime_error("cannot read file: " + path);
            std::ostringstream ss;
            ss << f.rdbuf();
            return ss.str();
        }
        inline void write(const std::string& path, const std::string& content) {
            std::ofstream f(path, std::ios::binary);
            if (!f) throw std::runtime_error("cannot write file: " + path);
            f << content;
        }
        inline void append(const std::string& path, const std::string& content) {
            std::ofstream f(path, std::ios::binary | std::ios::app);
            if (!f) throw std::runtime_error("cannot append file: " + path);
            f << content;
        }
        inline bool exists(const std::string& path) {
            std::ifstream f(path);
            return f.good();
        }
        inline bool remove(const std::string& path) {
            return std::remove(path.c_str()) == 0;
        }
    }

    namespace system {
        inline long long exec(const std::string& cmd) {
            return (long long)std::system(cmd.c_str());
        }
        inline std::string env(const std::string& name) {
            const char* v = std::getenv(name.c_str());
            return v ? std::string(v) : "";
        }
    }
}
'''


class Transpiler:
    def __init__(self, entry_file):
        self.entry_file = os.path.abspath(entry_file)
        self.loaded = set()
        self.c_includes = []
        self.link_libs = []
        self.c_namespaces = set()
        self.classes = set()
        self.enums = set()
        self.decls = []
        self.arrow_funcs = {}
        self.has_main_args = False
        self.main_ns = None

    def load(self, path):
        path = os.path.abspath(path)
        if path in self.loaded:
            return
        self.loaded.add(path)
        try:
            with open(path, encoding='utf-8-sig') as f:
                src = f.read()
        except OSError as e:
            raise CPError("cannot read '%s': %s" % (path, e.strerror))
        try:
            items = Parser(lex(src)).program()
        except CPError as e:
            e.file = e.file or path
            raise
        self.collect(items, os.path.dirname(path), [])

    def collect(self, items, base, ns):
        for it in items:
            if it.kind == 'inc':
                self.handle_include(it.name, base, it.line)
            elif it.kind == 'ns':
                self.collect(it.items, base, ns + it.parts)
            elif it.kind == 'class':
                self.classes.add(it.name)
                self.decls.append((ns, it))
            elif it.kind == 'numerate':
                self.enums.add(it.name)
                self.decls.append((ns, it))
            elif it.kind == 'func':
                if it.arrow:
                    self.arrow_funcs[it.name] = it
                if it.name == 'main':
                    self.main_ns = ns
                    if it.arrow:
                        self.has_main_args = True
                self.decls.append((ns, it))
            elif it.kind == 'rawc':
                self.decls.append((ns, it))

    def handle_include(self, name, base, line):
        if name == 'std':
            return
        if name.endswith('.h') or name.endswith('.hpp') or name in ('windows', 'xinput'):
            hdr = name if (name.endswith('.h') or name.endswith('.hpp')) else name + '.h'
            if hdr not in self.c_includes:
                self.c_includes.append(hdr)
            ns_name = hdr.split('.')[0].split('/')[-1]
            self.c_namespaces.add(ns_name)
            if ns_name == 'xinput' and '-lxinput' not in self.link_libs:
                self.link_libs.append('-lxinput')
            if ns_name == 'windows':
                for lib in ('-luser32', '-lgdi32', '-lwinmm'):
                    if lib not in self.link_libs:
                        self.link_libs.append(lib)
            return
        for cand in (name, name + '.cp'):
            p = os.path.join(base, cand)
            if os.path.isfile(p):
                self.load(p)
                return
        raise CPError("#include<%s>: library not found" % name, line)

    def cpp_type(self, ty, for_class_ptr=True):
        if ty.base == 'int':
            t = 'long long'
        elif ty.base in ('float', 'double'):
            t = 'double'
        elif ty.base == 'text':
            t = 'std::string'
        elif ty.base == 'bool':
            t = 'bool'
        elif ty.base == 'void':
            t = 'void'
        elif ty.base == 'var':
            t = 'auto'
        else:
            raw_base = self.resolve_c_name(ty.base)
            if ty.gargs:
                ga = ', '.join(self.cpp_type(g, True) for g in ty.gargs)
                raw_base = f"{raw_base}<{ga}>"
            if for_class_ptr and ty.base in self.classes:
                t = f"std::shared_ptr<{raw_base}>"
            else:
                t = raw_base
        if ty.arr is not None:
            return f"CpList<{t}>"
        return t

    def resolve_c_name(self, name):
        parts = name.split('.')
        if len(parts) > 1 and parts[0] in self.c_namespaces:
            return parts[-1]
        return name.replace('.', '::')

    def default_val(self, ty):
        if ty.arr is not None:
            return "{}"
        if ty.base == 'int':
            return "0"
        if ty.base in ('float', 'double'):
            return "0.0"
        if ty.base == 'text':
            return '""'
        if ty.base == 'bool':
            return "false"
        if ty.base in self.classes:
            return "nullptr"
        return "{}"

    def wrap_limit(self, ty, expr_cpp, name):
        if ty.limits is None:
            return expr_cpp
        max_c = self.emit_expr(ty.limits[0]) if len(ty.limits) > 0 and ty.limits[0] is not None else "-1"
        has_max = "true" if len(ty.limits) > 1 and ty.limits[1] is not None else "false"
        max_v = self.emit_expr(ty.limits[1]) if len(ty.limits) > 1 and ty.limits[1] is not None else "0"
        has_min = "true" if len(ty.limits) > 2 and ty.limits[2] is not None else "false"
        min_v = self.emit_expr(ty.limits[2]) if len(ty.limits) > 2 and ty.limits[2] is not None else "0"
        fn = os.path.basename(self.entry_file).replace('\\', '\\\\').replace('"', '\\"')
        if ty.base == 'int':
            return f'cp_check_int({expr_cpp}, {max_c}, {has_max}, {max_v}, {has_min}, {min_v}, "{name}", "{fn}", {ty.line})'
        if ty.base in ('float', 'double'):
            return f'cp_check_float({expr_cpp}, {max_c}, {has_max}, {max_v}, {has_min}, {min_v}, "{name}", "{fn}", {ty.line})'
        if ty.base == 'text':
            return f'cp_check_text({expr_cpp}, {max_c}, "{name}", "{fn}", {ty.line})'
        return expr_cpp

    def emit(self):
        self.load(self.entry_file)
        out = []
        for h in self.c_includes:
            out.append(f"#include <{h}>")
        out.append(CPP_RUNTIME)
        for ns, it in self.decls:
            code = self.emit_top_decl(it)
            if ns:
                ns_open = " ".join(f"namespace {p} {{" for p in ns)
                ns_close = " ".join("}" for _ in ns)
                out.append(f"{ns_open}\n{code}\n{ns_close}")
            else:
                out.append(code)
        main_call = "::".join(self.main_ns + ['main']) if self.main_ns else 'main'
        if self.has_main_args:
            out.append(f"""
int main(int argc, char** argv) {{
    try {{
        CpList<std::string> args;
        for (int i = 1; i < argc; ++i) args.add(std::string(argv[i]));
        return (int){main_call}(args);
    }} catch (const std::exception& e) {{
        std::cerr << e.what() << "\\n";
        return 1;
    }}
}}""")
        else:
            out.append(f"""
int main(int argc, char** argv) {{
    try {{
        return (int){main_call}();
    }} catch (const std::exception& e) {{
        std::cerr << e.what() << "\\n";
        return 1;
    }}
}}""")
        return "\n".join(out)

    def emit_top_decl(self, it):
        if it.kind == 'rawc':
            return it.code
        if it.kind == 'numerate':
            entries = []
            for ename, ev in it.entries:
                if ev is not None:
                    entries.append(f"{ename} = {self.emit_expr(ev)}")
                else:
                    entries.append(ename)
            return f"enum {it.name} {{ {', '.join(entries)} }};"
        if it.kind == 'class':
            return self.emit_class(it)
        if it.kind == 'func':
            return self.emit_func(it, in_class=False)
        return ""

    def emit_class(self, it):
        lines = []
        if it.gparams:
            gp = ", ".join(f"typename {g}" for g in it.gparams)
            lines.append(f"template <{gp}>")
        lines.append(f"struct {it.name} : public std::enable_shared_from_this<{it.name}{('<' + ', '.join(it.gparams) + '>') if it.gparams else ''}> {{")
        all_params = it.bparams + it.pparams
        for ty, nm in all_params:
            lines.append(f"    {self.cpp_type(ty)} {nm};")
        for m in it.members:
            if m.kind == 'vardecl':
                ct = self.cpp_type(m.ty)
                if m.init is not None:
                    iv = self.wrap_limit(m.ty, self.emit_expr(m.init), m.name)
                    lines.append(f"    {ct} {m.name} = {iv};")
                else:
                    lines.append(f"    {ct} {m.name} = {self.default_val(m.ty)};")
        if all_params:
            ctor_args = ", ".join(f"{self.cpp_type(ty)} _{nm}" for ty, nm in all_params)
            ctor_inits = ", ".join(f"{nm}(_{nm})" for _, nm in all_params)
            lines.append(f"    {it.name}({ctor_args}) : {ctor_inits} {{}}")
        else:
            lines.append(f"    {it.name}() = default;")
        for m in it.members:
            if m.kind == 'func':
                lines.append(self.emit_func(m, in_class=True))
            elif m.kind == 'rawc':
                lines.append("    " + m.code)
        lines.append("};")
        return "\n".join(lines)

    def emit_func(self, it, in_class=False):
        if it.name == 'main' and not in_class:
            ret_t = "long long"
            if it.arrow:
                aty, anm = it.arrow[0]
                params = f"CpList<std::string> {anm}"
            else:
                params = ""
            body = self.emit_block(it.body)
            return f"{ret_t} main({params}) {body}"

        ret_t = self.cpp_type(it.ret)
        p_list = [f"{self.cpp_type(ty)} {nm}" for ty, nm in it.params]
        if it.arrow:
            for ty, nm in it.arrow:
                p_list.append(f"{self.cpp_type(ty)} {nm}")
            params = ", ".join(p_list)
            arrow_ret = "long long" if ret_t == "void" else ret_t
            lines = [f"CpArrow<{arrow_ret}> {it.name}({params}) {{"]
            lines.append(f"    CpArrow<{arrow_ret}> _arrow;")
            body_code = self.emit_block(it.body, arrow_param=it.arrow[0][1])
            if ".enter(" in body_code:
                lines.append(f"    {body_code}")
            else:
                lines.append(f"    _arrow.enter(\"execute\", [=]() {body_code});")
            lines.append("    return _arrow;")
            lines.append("}")
            return "\n".join(lines)
        params = ", ".join(p_list)
        static_kw = "static " if (in_class and 'static' in it.mods) else ""
        body = self.emit_block(it.body)
        return f"{static_kw}{ret_t} {it.name}({params}) {body}"

    def emit_block(self, b, arrow_param=None):
        out = ["{"]
        for s in b.stmts:
            out.append(self.emit_stmt(s, arrow_param))
        out.append("}")
        return "\n".join(out)

    def emit_stmt(self, s, arrow_param=None):
        if s.kind == 'rawc':
            return s.code
        if s.kind == 'block':
            return self.emit_block(s, arrow_param)
        if s.kind == 'vardecl':
            ct = self.cpp_type(s.ty)
            if s.init is not None:
                val = self.wrap_limit(s.ty, self.emit_expr(s.init), s.name)
                if s.ty.arr is not None and isinstance(s.ty.arr, N):
                    mx = self.emit_expr(s.ty.arr)
                    return f"{ct} {s.name} = {ct}(({val}).data, {mx});"
                return f"{ct} {s.name} = {val};"
            if s.ty.arr is not None and isinstance(s.ty.arr, N):
                mx = self.emit_expr(s.ty.arr)
                return f"{ct} {s.name}; {s.name}.max_len = {mx};"
            return f"{ct} {s.name} = {self.default_val(s.ty)};"
        if s.kind == 'exprstmt':
            if arrow_param and s.e.kind == 'call' and s.e.fn.kind == 'attr' and s.e.fn.name == 'enter':
                kind_expr = self.emit_expr(s.e.args[0])
                lam_expr = self.emit_expr(s.e.args[1])
                return f"_arrow.enter({kind_expr}, {lam_expr});"
            return self.emit_expr(s.e) + ";"
        if s.kind == 'if':
            t = self.emit_stmt(s.then, arrow_param)
            e = f" else {self.emit_stmt(s.els, arrow_param)}" if s.els else ""
            return f"if ({self.emit_expr(s.cond)}) {t}{e}"
        if s.kind == 'while':
            return f"while ({self.emit_expr(s.cond)}) {self.emit_stmt(s.body, arrow_param)}"
        if s.kind == 'for':
            init = self.emit_stmt(s.init, arrow_param).rstrip(';') if s.init else ""
            cond = self.emit_expr(s.cond) if s.cond else ""
            step = self.emit_expr(s.step) if s.step else ""
            return f"for ({init}; {cond}; {step}) {self.emit_stmt(s.body, arrow_param)}"
        if s.kind == 'foreach':
            return f"for ({self.cpp_type(s.ty)} {s.name} : {self.emit_expr(s.it)}) {self.emit_stmt(s.body, arrow_param)}"
        if s.kind == 'return':
            return f"return {self.emit_expr(s.e)};" if s.e else "return;"
        if s.kind == 'break':
            return "break;"
        if s.kind == 'continue':
            return "continue;"
        return ""

    def emit_expr(self, e):
        if e.kind == 'num':
            return repr(e.val)
        if e.kind == 'bool':
            return 'true' if e.val else 'false'
        if e.kind == 'null':
            return 'nullptr'
        if e.kind == 'this':
            return 'this'
        if e.kind == 'cexpr':
            return e.code
        if e.kind == 'str':
            escaped = e.val.replace('\\', '\\\\').replace('"', '\\"').replace('\n', '\\n').replace('\r', '\\r').replace('\t', '\\t')
            return f'std::string("{escaped}")'
        if e.kind == 'istr':
            parts = []
            i = 0
            raw = e.raw
            n = len(raw)
            while i < n:
                j = raw.find('${', i)
                if j < 0:
                    lit = unescape(raw[i:])
                    esc = lit.replace('\\', '\\\\').replace('"', '\\"').replace('\n', '\\n').replace('\r', '\\r').replace('\t', '\\t')
                    parts.append(f'std::string("{esc}")')
                    break
                if j > i:
                    lit = unescape(raw[i:j])
                    esc = lit.replace('\\', '\\\\').replace('"', '\\"').replace('\n', '\\n').replace('\r', '\\r').replace('\t', '\\t')
                    parts.append(f'std::string("{esc}")')
                k = j + 2
                depth = 1
                while k < n and depth > 0:
                    if raw[k] == '{':
                        depth += 1
                    elif raw[k] == '}':
                        depth -= 1
                    k += 1
                sub_expr = Parser(lex(raw[j + 2:k - 1], e.line)).expr()
                parts.append(f'cp_fmt({self.emit_expr(sub_expr)})')
                i = k
            return "(" + " + ".join(parts) + ")" if parts else 'std::string("")'
        if e.kind == 'id':
            if e.name == 'std':
                return 'cp_std'
            if e.name == 'console':
                return 'cp_std'
            return e.name
        if e.kind == 'list':
            items = ", ".join(self.emit_expr(x) for x in e.items)
            return f"{{{items}}}"
        if e.kind == 'lambda':
            return f"[=]() {self.emit_block(e.body)}"
        if e.kind == 'new':
            raw_name = self.resolve_c_name(e.name)
            ga = f"<{', '.join(self.cpp_type(g, True) for g in e.gargs)}>" if e.gargs else ""
            args = ", ".join(self.emit_expr(a) for a in (e.bargs + e.pargs))
            return f"std::make_shared<{raw_name}{ga}>({args})"
        if e.kind == 'attr':
            obj_code = self.emit_expr(e.obj)
            if e.obj.kind == 'id' and e.obj.name in self.c_namespaces:
                return e.name
            if e.obj.kind == 'id' and e.obj.name in ('std', 'console'):
                if e.name == 'write':
                    return 'cp_std::print'
                return f"cp_std::{e.name}"
            if e.obj.kind == 'attr' and e.obj.obj.kind == 'id' and e.obj.obj.name == 'std':
                return f"{obj_code}::{e.name}"
            if e.obj.kind == 'id' and e.obj.name in self.enums:
                return f"{e.obj.name}::{e.name}"
            if e.name == 'length':
                return f"{obj_code}.length()"
            if e.name == 'add':
                return f"{obj_code}.add"
            if e.obj.kind == 'this':
                return f"this->{e.name}"
            if e.obj.kind == 'id' and e.obj.name in self.classes:
                return f"{e.obj.name}::{e.name}"
            return f"{obj_code}->{e.name}" if not self.is_value_obj(e.obj) else f"{obj_code}.{e.name}"
        if e.kind == 'call':
            fn_code = self.emit_expr(e.fn)
            args = ", ".join(self.emit_expr(a) for a in e.args)
            return f"{fn_code}({args})"
        if e.kind == 'index':
            return f"{self.emit_expr(e.obj)}[{self.emit_expr(e.idx)}]"
        if e.kind == 'arrow':
            t_code = self.emit_expr(e.target)
            trig = e.trig or 'execute'
            if t_code in ('cp_std::println', 'cp_std::print'):
                items = ", ".join(f"cp_fmt({self.emit_expr(d)})" for d in e.data)
                return f"{t_code}({{{items}}})"
            if t_code == 'cp_std::readLine':
                arg = f"cp_fmt({self.emit_expr(e.data[0])})" if e.data else '""'
                return f"cp_std::readLine({arg})"
            if t_code in ('cp_std::random::integer', 'cp_std::random::decimal'):
                a0 = self.emit_expr(e.data[0])
                a1 = self.emit_expr(e.data[1])
                return f"{t_code}({a0}, {a1})"
            args = ", ".join(self.emit_expr(d) for d in e.data)
            return f"{t_code}({args}).{trig}()"
        if e.kind == 'un':
            return f"({e.op}{self.emit_expr(e.e)})"
        if e.kind == 'post':
            return f"({self.emit_expr(e.e)}{e.op})"
        if e.kind == 'bin':
            return f"({self.emit_expr(e.l)} {e.op} {self.emit_expr(e.r)})"
        if e.kind == 'assign':
            return f"({self.emit_expr(e.left)} {e.op} {self.emit_expr(e.right)})"
        if e.kind == 'tern':
            return f"({self.emit_expr(e.c)} ? {self.emit_expr(e.t)} : {self.emit_expr(e.f)})"
        return ""

    def is_value_obj(self, obj):
        if obj.kind == 'attr':
            return obj.name in ('Gamepad', 'bLeftTrigger', 'bRightTrigger') or (obj.obj.kind == 'id' and obj.obj.name not in self.classes)
        if obj.kind == 'id':
            return obj.name in self.c_namespaces
        return False


def compile_cpp(cpp_code, out_exe, link_libs):
    with tempfile.NamedTemporaryFile(suffix='.cpp', delete=False, mode='w', encoding='utf-8') as tf:
        tf.write(cpp_code)
        cpp_path = tf.name
    try:
        cmd = ['g++', '-std=c++17', '-O2', cpp_path, '-o', out_exe] + link_libs
        res = subprocess.run(cmd, capture_output=True, text=True)
        if res.returncode != 0:
            raise CPError("native C++ compilation failed:\n" + res.stderr)
    finally:
        if os.path.exists(cpp_path):
            os.remove(cpp_path)


def report(e, default_file):
    f = os.path.basename(e.file or default_file or '?')
    loc = "%s:%s" % (f, e.line) if e.line else f
    sys.stderr.write("%s: error: %s\n" % (loc, e.msg))


def main(argv):
    if len(argv) < 2 or argv[1] in ('-h', '--help', 'help'):
        print("cpct %s - C%% native compiler\n\n  cpct run <file.cp> [args...]\n  cpct build <file.cp> [-o out.exe]\n  cpct check <file.cp>\n  cpct version" % VERSION)
        return 0
    cmd = argv[1]
    if cmd in ('version', '--version'):
        print("cpct %s" % VERSION)
        return 0
    if cmd not in ('run', 'check', 'build') or len(argv) < 3:
        sys.stderr.write("usage: cpct run <file.cp> [args...] | cpct build <file.cp> [-o out.exe] | cpct check <file.cp>\n")
        return 2
    path = argv[2]
    tr = Transpiler(path)
    try:
        cpp = tr.emit()
        if cmd == 'check':
            print("%s: no syntax errors" % os.path.basename(path))
            return 0
        if cmd == 'build':
            out_exe = os.path.splitext(path)[0] + ('.exe' if os.name == 'nt' else '')
            if '-o' in argv[3:]:
                idx = argv.index('-o', 3)
                if idx + 1 < len(argv):
                    out_exe = argv[idx + 1]
            compile_cpp(cpp, out_exe, tr.link_libs)
            print("built: %s" % out_exe)
            return 0
        with tempfile.NamedTemporaryFile(suffix='.exe' if os.name == 'nt' else '', delete=False) as tf:
            tmp_exe = tf.name
        try:
            compile_cpp(cpp, tmp_exe, tr.link_libs)
            res = subprocess.run([tmp_exe] + argv[3:])
            return res.returncode
        finally:
            if os.path.exists(tmp_exe):
                os.remove(tmp_exe)
    except CPError as e:
        report(e, path)
        return 1
    except KeyboardInterrupt:
        return 130


if __name__ == '__main__':
    sys.exit(main(sys.argv))
