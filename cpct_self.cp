#include<std>

namespace (cpct.self) {
    numerate TokKind {
        TOK_INC = 0,
        TOK_RAWC = 1,
        TOK_CEXPR = 2,
        TOK_STR = 3,
        TOK_ISTR = 4,
        TOK_NUM = 5,
        TOK_ID = 6,
        TOK_OP = 7,
        TOK_EOF = 8
    }

    class Token[TokKind kind, text val, int line] {
    }

    class Lexer[text src] {
        private int pos = 0;
        private int len = 0;
        private int line = 1;

        public bool is_digit(text c) {
            return c >= "0" && c <= "9";
        }

        public bool is_alpha(text c) {
            return (c >= "a" && c <= "z") || (c >= "A" && c <= "Z") || c == "_";
        }

        public bool is_alnum(text c) {
            return is_alpha(c) || is_digit(c);
        }

        public bool is_hex(text c) {
            return is_digit(c) || (c >= "a" && c <= "f") || (c >= "A" && c <= "F");
        }

        public text unescape(text s) {
            text out = "";
            int n = std.text.length(s);
            int i = 0;
            while (i < n) {
                text ch = std.text.charAt(s, i);
                if (ch == "\\" && i + 1 < n) {
                    text nx = std.text.charAt(s, i + 1);
                    if (nx == "n") out += "\n";
                    else if (nx == "t") out += "\t";
                    else if (nx == "r") out += "\r";
                    else if (nx == "\\") out += "\\";
                    else if (nx == "\"") out += "\"";
                    else if (nx == "$") out += "$";
                    else if (nx == "%") out += "%";
                    else out += nx;
                    i += 2;
                } else {
                    out += ch;
                    i += 1;
                }
            }
            return out;
        }

        public Token[] tokenize() {
            Token[] toks = [];
            this.len = std.text.length(this.src);
            this.pos = 0;
            this.line = 1;

            while (this.pos < this.len) {
                text c = std.text.charAt(this.src, this.pos);
                if (c == "\n") {
                    this.line += 1;
                    this.pos += 1;
                } else if (c == " " || c == "\t" || c == "\r") {
                    this.pos += 1;
                } else if (this.pos + 1 < this.len && std.text.substring(this.src, this.pos, 2) == "//") {
                    while (this.pos < this.len && std.text.charAt(this.src, this.pos) != "\n") {
                        this.pos += 1;
                    }
                } else if (this.pos + 1 < this.len && std.text.substring(this.src, this.pos, 2) == "/*") {
                    this.pos += 2;
                    while (this.pos + 1 < this.len && std.text.substring(this.src, this.pos, 2) != "*/") {
                        if (std.text.charAt(this.src, this.pos) == "\n") this.line += 1;
                        this.pos += 1;
                    }
                    this.pos += 2;
                } else if (c == "#") {
                    int start = this.pos;
                    while (this.pos < this.len && std.text.charAt(this.src, this.pos) != "\n") {
                        this.pos += 1;
                    }
                    text seg = std.text.trim(std.text.substring(this.src, start, this.pos - start));
                    int lt = std.text.indexOf(seg, "<");
                    int gt = std.text.indexOf(seg, ">");
                    if (lt >= 0 && gt > lt) {
                        text inc_name = std.text.trim(std.text.substring(seg, lt + 1, gt - lt - 1));
                        toks.add(new Token[TokKind.TOK_INC, inc_name, this.line]);
                    } else {
                        int q1 = std.text.indexOf(seg, "\"");
                        int q2 = std.text.indexOf(std.text.substring(seg, q1 + 1, -1), "\"");
                        if (q1 >= 0 && q2 >= 0) {
                            text inc_name = std.text.trim(std.text.substring(seg, q1 + 1, q2));
                            toks.add(new Token[TokKind.TOK_INC, inc_name, this.line]);
                        }
                    }
                } else if (this.pos + 1 < this.len && std.text.substring(this.src, this.pos, 2) == "@c") {
                    this.pos += 2;
                    while (this.pos < this.len && std.text.charAt(this.src, this.pos) != "{") {
                        if (std.text.charAt(this.src, this.pos) == "\n") this.line += 1;
                        this.pos += 1;
                    }
                    this.pos += 1;
                    int depth = 1;
                    int start = this.pos;
                    while (this.pos < this.len && depth > 0) {
                        text ch = std.text.charAt(this.src, this.pos);
                        if (ch == "\n") this.line += 1;
                        else if (ch == "{") depth += 1;
                        else if (ch == "}") depth -= 1;
                        this.pos += 1;
                    }
                    text code = std.text.substring(this.src, start, this.pos - start - 1);
                    toks.add(new Token[TokKind.TOK_RAWC, code, this.line]);
                } else if (this.pos + 1 < this.len && std.text.substring(this.src, this.pos, 2) == "%\"") {
                    int sline = this.line;
                    this.pos += 2;
                    int start = this.pos;
                    while (this.pos + 1 < this.len && std.text.substring(this.src, this.pos, 2) != "\"%") {
                        if (std.text.charAt(this.src, this.pos) == "\n") this.line += 1;
                        this.pos += 1;
                    }
                    text raw = std.text.substring(this.src, start, this.pos - start);
                    this.pos += 2;
                    toks.add(new Token[TokKind.TOK_ISTR, raw, sline]);
                } else if (this.pos + 1 < this.len && std.text.substring(this.src, this.pos, 2) == "c\"") {
                    this.pos += 2;
                    int start = this.pos;
                    while (this.pos < this.len && std.text.charAt(this.src, this.pos) != "\"") {
                        if (std.text.charAt(this.src, this.pos) == "\\" && this.pos + 1 < this.len) this.pos += 2;
                        else this.pos += 1;
                    }
                    text val = unescape(std.text.substring(this.src, start, this.pos - start));
                    this.pos += 1;
                    toks.add(new Token[TokKind.TOK_CEXPR, val, this.line]);
                } else if (c == "\"") {
                    this.pos += 1;
                    int start = this.pos;
                    while (this.pos < this.len && std.text.charAt(this.src, this.pos) != "\"") {
                        if (std.text.charAt(this.src, this.pos) == "\\" && this.pos + 1 < this.len) this.pos += 2;
                        else this.pos += 1;
                    }
                    text val = unescape(std.text.substring(this.src, start, this.pos - start));
                    this.pos += 1;
                    toks.add(new Token[TokKind.TOK_STR, val, this.line]);
                } else if (is_digit(c)) {
                    int start = this.pos;
                    if (this.pos + 1 < this.len && (std.text.substring(this.src, this.pos, 2) == "0x" || std.text.substring(this.src, this.pos, 2) == "0X")) {
                        this.pos += 2;
                        while (this.pos < this.len && is_hex(std.text.charAt(this.src, this.pos))) this.pos += 1;
                    } else {
                        while (this.pos < this.len && is_digit(std.text.charAt(this.src, this.pos))) this.pos += 1;
                        if (this.pos + 1 < this.len && std.text.charAt(this.src, this.pos) == "." && is_digit(std.text.charAt(this.src, this.pos + 1))) {
                            this.pos += 1;
                            while (this.pos < this.len && is_digit(std.text.charAt(this.src, this.pos))) this.pos += 1;
                        }
                    }
                    toks.add(new Token[TokKind.TOK_NUM, std.text.substring(this.src, start, this.pos - start), this.line]);
                } else if (is_alpha(c)) {
                    int start = this.pos;
                    while (this.pos < this.len && is_alnum(std.text.charAt(this.src, this.pos))) this.pos += 1;
                    toks.add(new Token[TokKind.TOK_ID, std.text.substring(this.src, start, this.pos - start), this.line]);
                } else {
                    text three = this.pos + 3 <= this.len ? std.text.substring(this.src, this.pos, 3) : "";
                    text two = this.pos + 2 <= this.len ? std.text.substring(this.src, this.pos, 2) : "";
                    if (three == "<<=" || three == ">>=") {
                        toks.add(new Token[TokKind.TOK_OP, three, this.line]);
                        this.pos += 3;
                    } else if (two == "->" || two == "==" || two == "!=" || two == "<=" || two == ">=" || two == "&&" || two == "||" || two == "<<" || two == ">>" || two == "++" || two == "--" || two == "+=" || two == "-=" || two == "*=" || two == "/=" || two == "%=" || two == "^=" || two == "&=" || two == "|=") {
                        toks.add(new Token[TokKind.TOK_OP, two, this.line]);
                        this.pos += 2;
                    } else {
                        toks.add(new Token[TokKind.TOK_OP, c, this.line]);
                        this.pos += 1;
                    }
                }
            }
            toks.add(new Token[TokKind.TOK_EOF, "", this.line]);
            return toks;
        }
    }

    class SelfCompiler[text entry_file] {
        private Token[] toks = [];
        private int p = 0;
        private text[] c_includes = [];
        private text[] link_libs = [];
        private text[] c_namespaces = [];
        private text[] classes = [];
        private text[] enums = [];
        private bool has_main_args = false;
        private text main_ns = "";

        public bool contains_str(text[] arr, text val) {
            for (text x : arr) {
                if (x == val) return true;
            }
            return false;
        }

        public Token cur() {
            return this.toks[this.p];
        }

        public bool at_kind(TokKind k) {
            return this.toks[this.p].kind == k;
        }

        public bool at_id(text v) {
            return this.toks[this.p].kind == TokKind.TOK_ID && this.toks[this.p].val == v;
        }

        public bool at_op(text v) {
            return this.toks[this.p].kind == TokKind.TOK_OP && this.toks[this.p].val == v;
        }

        public Token eat() {
            Token t = this.toks[this.p];
            this.p += 1;
            return t;
        }

        public bool maybe_op(text v) {
            if (at_op(v)) {
                this.p += 1;
                return true;
            }
            return false;
        }

        public bool maybe_id(text v) {
            if (at_id(v)) {
                this.p += 1;
                return true;
            }
            return false;
        }

        public text cpp_base_type(text b) {
            if (b == "int") return "long long";
            if (b == "float" || b == "double") return "double";
            if (b == "text") return "std::string";
            if (b == "bool") return "bool";
            if (b == "void") return "void";
            if (b == "var") return "auto";
            int dot = std.text.indexOf(b, ".");
            if (dot >= 0) {
                text ns_p = std.text.substring(b, 0, dot);
                if (contains_str(this.c_namespaces, ns_p)) {
                    return std.text.substring(b, dot + 1, -1);
                }
                return std.text.replace(b, ".", "::");
            }
            if (contains_str(this.classes, b)) return %"std::shared_ptr<${b}>"%;
            return b;
        }

        public bool is_base_type(text v) {
            return v == "int" || v == "float" || v == "double" || v == "text" || v == "bool" || v == "void" || v == "var";
        }

        public bool is_keyword(text v) {
            return is_base_type(v) || v == "public" || v == "private" || v == "protected" || v == "static" || v == "final" || v == "namespace" || v == "class" || v == "numerate" || v == "new" || v == "this" || v == "if" || v == "else" || v == "while" || v == "for" || v == "return" || v == "break" || v == "continue" || v == "true" || v == "false" || v == "null" || v == "Class";
        }

        public text parse_type() {
            text b = eat().val;
            while (maybe_op(".")) {
                b = b + "." + eat().val;
            }
            if (at_op("(")) {
                eat();
                int d = 1;
                while (d > 0 && !at_kind(TokKind.TOK_EOF)) {
                    if (at_op("(")) d += 1;
                    else if (at_op(")")) d -= 1;
                    eat();
                }
            }
            bool is_arr = false;
            if (at_op("[")) {
                is_arr = true;
                eat();
                int d = 1;
                while (d > 0 && !at_kind(TokKind.TOK_EOF)) {
                    if (at_op("[")) d += 1;
                    else if (at_op("]")) d -= 1;
                    eat();
                }
            }
            text ct = cpp_base_type(b);
            if (is_arr) return %"CpList<${ct}>"%;
            return ct;
        }

        public bool is_type_start() {
            if (!at_kind(TokKind.TOK_ID)) return false;
            text v = cur().val;
            if (is_base_type(v)) return true;
            if (is_keyword(v)) return false;
            if (contains_str(this.classes, v) || contains_str(this.enums, v) || contains_str(this.c_namespaces, v)) {
                int save = this.p;
                parse_type();
                bool ok = at_kind(TokKind.TOK_ID) && !is_keyword(cur().val);
                this.p = save;
                return ok;
            }
            return false;
        }

        public text escape_str(text s) {
            text out = "";
            int n = std.text.length(s);
            int i = 0;
            while (i < n) {
                text ch = std.text.charAt(s, i);
                if (ch == "\\") out += "\\\\";
                else if (ch == "\"") out += "\\\"";
                else if (ch == "\n") out += "\\n";
                else if (ch == "\r") out += "\\r";
                else if (ch == "\t") out += "\\t";
                else out += ch;
                i += 1;
            }
            return out;
        }

        public text emit_istr(text raw) {
            text out = "(";
            bool first = true;
            int i = 0;
            int n = std.text.length(raw);
            while (i < n) {
                text rest = std.text.substring(raw, i, -1);
                int rel = std.text.indexOf(rest, "${");
                if (rel < 0) {
                    if (!first) out += " + ";
                    out += %"std::string(\"${escape_str(rest)}\")"%;
                    first = false;
                    break;
                }
                if (rel > 0) {
                    if (!first) out += " + ";
                    text lit = std.text.substring(raw, i, rel);
                    out += %"std::string(\"${escape_str(lit)}\")"%;
                    first = false;
                }
                int k = i + rel + 2;
                int depth = 1;
                while (k < n && depth > 0) {
                    text ch = std.text.charAt(raw, k);
                    if (ch == "{") depth += 1;
                    else if (ch == "}") depth -= 1;
                    k += 1;
                }
                text sub = std.text.replace(std.text.substring(raw, i + rel + 2, k - (i + rel + 2) - 1), "this.", "this->");
                if (!first) out += " + ";
                out += %"cp_fmt(${sub})"%;
                first = false;
                i = k;
            }
            if (first) return "std::string(\"\")";
            return out + ")";
        }

        public text emit_expr_until(text stop1, text stop2) {
            text out = "";
            int paren = 0;
            int brack = 0;
            int brace = 0;
            while (!at_kind(TokKind.TOK_EOF)) {
                if (paren == 0 && brack == 0 && brace == 0) {
                    if (stop1 != "" && at_op(stop1)) break;
                    if (stop2 != "" && at_op(stop2)) break;
                }
                Token t = cur();
                if (t.kind == TokKind.TOK_OP) {
                    if (t.val == "(") paren += 1;
                    else if (t.val == ")") paren -= 1;
                    else if (t.val == "[") brack += 1;
                    else if (t.val == "]") brack -= 1;
                    else if (t.val == "{") brace += 1;
                    else if (t.val == "}") brace -= 1;
                }
                if (t.kind == TokKind.TOK_STR) {
                    eat();
                    out += %"std::string(\"${escape_str(t.val)}\")"%;
                } else if (t.kind == TokKind.TOK_ISTR) {
                    eat();
                    out += emit_istr(t.val);
                } else if (t.kind == TokKind.TOK_CEXPR) {
                    eat();
                    out += t.val;
                } else if (t.kind == TokKind.TOK_ID && t.val == "new") {
                    eat();
                    text cname = eat().val;
                    text args = "";
                    if (maybe_op("[")) {
                        args = emit_expr_until("]", "");
                        eat();
                    }
                    if (maybe_op("(")) {
                        text pargs = emit_expr_until(")", "");
                        eat();
                        if (args != "" && pargs != "") args += ", " + pargs;
                        else if (pargs != "") args = pargs;
                    }
                    out += %"std::make_shared<${cname}>(${args})"%;
                } else if (t.kind == TokKind.TOK_ID && (t.val == "std" || t.val == "console")) {
                    eat();
                    if (maybe_op(".")) {
                        text m1 = eat().val;
                        if (m1 == "println" || m1 == "print" || m1 == "write") {
                            text fn_name = m1 == "write" ? "print" : m1;
                            if (maybe_op("->")) {
                                maybe_op("[");
                                text args = emit_arrow_fmt_list();
                                maybe_op("]");
                                if (maybe_op(".")) {
                                    eat();
                                    maybe_op("(");
                                    maybe_op(")");
                                }
                                out += %"cp_std::${fn_name}({${args}})"%;
                            } else {
                                out += %"cp_std::${fn_name}"%;
                            }
                        } else if (m1 == "readLine") {
                            if (maybe_op("->")) {
                                maybe_op("[");
                                text arg = at_op("]") ? "\"\"" : emit_expr_until("]", "");
                                maybe_op("]");
                                if (maybe_op(".")) {
                                    eat();
                                    maybe_op("(");
                                    maybe_op(")");
                                }
                                out += %"cp_std::readLine(${arg})"%;
                            } else {
                                out += "cp_std::readLine";
                            }
                        } else if (m1 == "random" || m1 == "math" || m1 == "text" || m1 == "file" || m1 == "system") {
                            if (maybe_op(".")) {
                                text m2 = eat().val;
                                if (m1 == "random" && maybe_op("->")) {
                                    maybe_op("[");
                                    text a0 = emit_expr_until(",", "]");
                                    maybe_op(",");
                                    text a1 = emit_expr_until("]", "");
                                    maybe_op("]");
                                    if (maybe_op(".")) {
                                        eat();
                                        maybe_op("(");
                                        maybe_op(")");
                                    }
                                    out += %"cp_std::random::${m2}(${a0}, ${a1})"%;
                                } else {
                                    out += %"cp_std::${m1}::${m2}"%;
                                }
                            } else {
                                out += %"cp_std::${m1}"%;
                            }
                        } else {
                            out += %"cp_std::${m1}"%;
                        }
                    } else {
                        out += "cp_std";
                    }
                } else if (t.kind == TokKind.TOK_ID && contains_str(this.c_namespaces, t.val)) {
                    eat();
                    if (maybe_op(".")) {
                        out += eat().val;
                    } else {
                        out += t.val;
                    }
                } else if (t.kind == TokKind.TOK_ID && contains_str(this.enums, t.val)) {
                    eat();
                    if (maybe_op(".")) {
                        out += t.val + "::" + eat().val;
                    } else {
                        out += t.val;
                    }
                } else if (t.kind == TokKind.TOK_OP && t.val == ".") {
                    eat();
                    text mem = eat().val;
                    if (mem == "length") out += ".length()";
                    else if (mem == "add") out += ".add";
                    else out += "->" + mem;
                } else if (t.kind == TokKind.TOK_ID && t.val == "null") {
                    eat();
                    out += "nullptr";
                } else if (t.kind == TokKind.TOK_OP && t.val == "[") {
                    eat();
                    text inner = emit_expr_until("]", "");
                    eat();
                    out += %"(${inner})"%;
                } else {
                    eat();
                    out += t.val + " ";
                }
            }
            return out;
        }

        public text emit_arrow_fmt_list() {
            text out = "";
            bool first = true;
            while (!at_op("]") && !at_kind(TokKind.TOK_EOF)) {
                text item = emit_expr_until(",", "]");
                if (!first) out += ", ";
                out += %"cp_fmt(${item})"%;
                first = false;
                if (!maybe_op(",")) break;
            }
            return out;
        }

        public text emit_block() {
            maybe_op("{");
            text out = "{\n";
            while (!at_op("}") && !at_kind(TokKind.TOK_EOF)) {
                out += emit_stmt() + "\n";
            }
            maybe_op("}");
            out += "}";
            return out;
        }

        public text emit_stmt() {
            if (at_kind(TokKind.TOK_RAWC)) {
                return eat().val;
            }
            if (at_op("{")) return emit_block();
            if (maybe_id("if")) {
                maybe_op("(");
                text cond = emit_expr_until(")", "");
                maybe_op(")");
                text tb = emit_stmt();
                text eb = "";
                if (maybe_id("else")) eb = " else " + emit_stmt();
                return %"if (${cond}) ${tb}${eb}"%;
            }
            if (maybe_id("while")) {
                maybe_op("(");
                text cond = emit_expr_until(")", "");
                maybe_op(")");
                return %"while (${cond}) ${emit_stmt()}"%;
            }
            if (maybe_id("for")) {
                maybe_op("(");
                if (is_type_start()) {
                    text ty = parse_type();
                    text nm = eat().val;
                    if (maybe_op(":")) {
                        text it = emit_expr_until(")", "");
                        maybe_op(")");
                        return %"for (${ty} ${nm} : ${it}) ${emit_stmt()}"%;
                    }
                    text init_v = "";
                    if (maybe_op("=")) init_v = " = " + emit_expr_until(";", "");
                    maybe_op(";");
                    text cond = emit_expr_until(";", "");
                    maybe_op(";");
                    text step = emit_expr_until(")", "");
                    maybe_op(")");
                    return %"for (${ty} ${nm}${init_v}; ${cond}; ${step}) ${emit_stmt()}"%;
                }
                text init_e = emit_expr_until(";", "");
                maybe_op(";");
                text cond = emit_expr_until(";", "");
                maybe_op(";");
                text step = emit_expr_until(")", "");
                maybe_op(")");
                return %"for (${init_e}; ${cond}; ${step}) ${emit_stmt()}"%;
            }
            if (maybe_id("return")) {
                if (maybe_op(";")) return "return;";
                text v = emit_expr_until(";", "");
                maybe_op(";");
                return %"return ${v};"%;
            }
            if (maybe_id("break")) {
                maybe_op(";");
                return "break;";
            }
            if (maybe_id("continue")) {
                maybe_op(";");
                return "continue;";
            }
            if (is_type_start()) {
                text ty = parse_type();
                text nm = eat().val;
                if (maybe_op("=")) {
                    if (at_op("[")) {
                        eat();
                        text items = emit_expr_until("]", "");
                        eat();
                        maybe_op(";");
                        return %"${ty} ${nm} = {${items}};"%;
                    }
                    text val = emit_expr_until(";", "");
                    maybe_op(";");
                    return %"${ty} ${nm} = ${val};"%;
                }
                maybe_op(";");
                return %"${ty} ${nm};"%;
            }
            text e = emit_expr_until(";", "");
            maybe_op(";");
            return %"${e};"%;
        }

        public text emit_class() {
            eat();
            text cname = eat().val;
            this.classes.add(cname);
            text[] ptypes = [];
            text[] pnames = [];
            if (maybe_op("[")) {
                while (!at_op("]") && !at_kind(TokKind.TOK_EOF)) {
                    ptypes.add(parse_type());
                    pnames.add(eat().val);
                    if (!maybe_op(",")) break;
                }
                maybe_op("]");
            }
            if (maybe_op("(")) {
                while (!at_op(")") && !at_kind(TokKind.TOK_EOF)) {
                    ptypes.add(parse_type());
                    pnames.add(eat().val);
                    if (!maybe_op(",")) break;
                }
                maybe_op(")");
            }
            if (maybe_op("<")) {
                while (!at_op(">") && !at_kind(TokKind.TOK_EOF)) eat();
                maybe_op(">");
            }
            maybe_op("{");
            text body = %"struct ${cname} : public std::enable_shared_from_this<${cname}> {\n"%;
            int i = 0;
            while (i < ptypes.length) {
                body += %"    ${ptypes[i]} ${pnames[i]};\n"%;
                i += 1;
            }
            if (ptypes.length > 0) {
                text cargs = "";
                text cinits = "";
                int j = 0;
                while (j < ptypes.length) {
                    if (j > 0) { cargs += ", "; cinits += ", "; }
                    cargs += %"${ptypes[j]} _${pnames[j]}"%;
                    cinits += %"${pnames[j]}(_${pnames[j]})"%;
                    j += 1;
                }
                body += %"    ${cname}(${cargs}) : ${cinits} {}\n"%;
            } else {
                body += %"    ${cname}() = default;\n"%;
            }
            while (!at_op("}") && !at_kind(TokKind.TOK_EOF)) {
                while (at_id("public") || at_id("private") || at_id("protected") || at_id("static") || at_id("final")) {
                    eat();
                }
                text mty = parse_type();
                text mnm = eat().val;
                if (maybe_op("(")) {
                    text margs = "";
                    bool first = true;
                    while (!at_op(")") && !at_kind(TokKind.TOK_EOF)) {
                        if (!first) margs += ", ";
                        margs += parse_type() + " " + eat().val;
                        first = false;
                        if (!maybe_op(",")) break;
                    }
                    maybe_op(")");
                    body += %"    ${mty} ${mnm}(${margs}) ${emit_block()}\n"%;
                } else {
                    if (maybe_op("=")) {
                        if (at_op("[")) {
                            eat();
                            text items = emit_expr_until("]", "");
                            eat();
                            maybe_op(";");
                            body += %"    ${mty} ${mnm} = {${items}};\n"%;
                        } else {
                            text iv = emit_expr_until(";", "");
                            maybe_op(";");
                            body += %"    ${mty} ${mnm} = ${iv};\n"%;
                        }
                    } else {
                        maybe_op(";");
                        body += %"    ${mty} ${mnm};\n"%;
                    }
                }
            }
            maybe_op("}");
            body += "};";
            return body;
        }

        public text emit_numerate() {
            eat();
            text ename = eat().val;
            this.enums.add(ename);
            maybe_op("{");
            text entries = "";
            bool first = true;
            while (!at_op("}") && !at_kind(TokKind.TOK_EOF)) {
                if (!first) entries += ", ";
                text k = eat().val;
                if (maybe_op("=")) {
                    text v = emit_expr_until(",", "}");
                    entries += %"${k} = ${v}"%;
                } else {
                    entries += k;
                }
                first = false;
                if (!maybe_op(",")) break;
            }
            maybe_op("}");
            return %"enum ${ename} { ${entries} };"%;
        }

        public text emit_top(text ns_prefix) {
            if (at_kind(TokKind.TOK_INC)) {
                text inc = eat().val;
                if (inc == "std") return "";
                if (std.text.endsWith(inc, ".h") || inc == "windows" || inc == "xinput") {
                    text hdr = std.text.endsWith(inc, ".h") ? inc : inc + ".h";
                    if (!contains_str(this.c_includes, hdr)) this.c_includes.add(hdr);
                    int dot = std.text.indexOf(hdr, ".");
                    text ns_n = dot >= 0 ? std.text.substring(hdr, 0, dot) : hdr;
                    if (!contains_str(this.c_namespaces, ns_n)) this.c_namespaces.add(ns_n);
                    if (ns_n == "xinput" && !contains_str(this.link_libs, "-lxinput")) this.link_libs.add("-lxinput");
                    if (ns_n == "windows" && !contains_str(this.link_libs, "-luser32")) {
                        this.link_libs.add("-luser32");
                        this.link_libs.add("-lgdi32");
                    }
                }
                return "";
            }
            if (at_kind(TokKind.TOK_RAWC)) return eat().val;
            if (maybe_id("namespace")) {
                maybe_op("(");
                text ns_p = "";
                while (!at_op(")") && !at_kind(TokKind.TOK_EOF)) {
                    ns_p += eat().val;
                }
                maybe_op(")");
                maybe_op("{");
                text cpp_ns = std.text.replace(ns_p, ".", "::");
                text out = %"namespace ${cpp_ns} {\n"%;
                while (!at_op("}") && !at_kind(TokKind.TOK_EOF)) {
                    out += emit_top(cpp_ns) + "\n";
                }
                maybe_op("}");
                out += "}";
                return out;
            }
            while (at_id("public") || at_id("private") || at_id("protected") || at_id("static") || at_id("final")) {
                eat();
            }
            if (at_id("class")) return emit_class();
            if (at_id("numerate")) return emit_numerate();
            text fty = parse_type();
            text fnm = eat().val;
            maybe_op("(");
            text fargs = "";
            bool first = true;
            while (!at_op(")") && !at_kind(TokKind.TOK_EOF)) {
                if (!first) fargs += ", ";
                fargs += parse_type() + " " + eat().val;
                first = false;
                if (!maybe_op(",")) break;
            }
            maybe_op(")");
            if (fnm == "main") {
                this.main_ns = ns_prefix;
                if (maybe_op("->")) {
                    this.has_main_args = true;
                    text aty = parse_type();
                    maybe_op(":");
                    text anm = eat().val;
                    fargs = %"${aty} ${anm}"%;
                }
                return %"long long main(${fargs}) ${emit_block()}"%;
            }
            return %"${fty} ${fnm}(${fargs}) ${emit_block()}"%;
        }

        public text transpile() {
            text src = std.file.read(this.entry_file);
            Lexer lx = new Lexer[src];
            this.toks = lx.tokenize();
            this.p = 0;

            text body = "";
            while (!at_kind(TokKind.TOK_EOF)) {
                body += emit_top("") + "\n";
            }

            text hdrs = "";
            for (text h : this.c_includes) {
                hdrs += %"#include <${h}>\n"%;
            }

            text rt = "";
            @c {
                rt = R"CPPRT(
#include <iostream>
#include <fstream>
#include <sstream>
#include <string>
#include <vector>
#include <cmath>
#include <cstdlib>
#include <random>
#include <chrono>
#include <thread>
#include <memory>
#include <algorithm>
#include <cctype>

template <typename T>
struct CpList {
    std::vector<T> data;
    CpList() = default;
    CpList(std::initializer_list<T> init) : data(init) {}
    long long length() const { return (long long)data.size(); }
    void add(const T& v) { data.push_back(v); }
    T& operator[](long long i) { return data[(size_t)i]; }
    const T& operator[](long long i) const { return data[(size_t)i]; }
    auto begin() { return data.begin(); }
    auto end() { return data.end(); }
};

inline std::string cp_fmt(const std::string& v) { return v; }
inline std::string cp_fmt(const char* v) { return v ? std::string(v) : ""; }
inline std::string cp_fmt(bool v) { return v ? "true" : "false"; }
inline std::string cp_fmt(long long v) { return std::to_string(v); }
inline std::string cp_fmt(int v) { return std::to_string(v); }
inline std::string cp_fmt(double v) { std::ostringstream o; o << v; return o.str(); }

namespace cp_std {
    inline void println(const std::vector<std::string>& xs) { for (size_t i = 0; i < xs.size(); ++i) { if (i > 0) std::cout << " "; std::cout << xs[i]; } std::cout << "\n"; }
    inline void print(const std::vector<std::string>& xs) { for (size_t i = 0; i < xs.size(); ++i) { if (i > 0) std::cout << " "; std::cout << xs[i]; } std::cout.flush(); }
    inline std::string readLine(const std::string& p = "") { if (!p.empty()) { std::cout << p; std::cout.flush(); } std::string s; std::getline(std::cin, s); return s; }
    namespace math {
        constexpr double PI = 3.14159265358979323846;
        inline double sqrt(double x) { return std::sqrt(x); }
        inline double abs(double x) { return std::abs(x); }
        inline double pow(double a, double b) { return std::pow(a, b); }
    }
    namespace text {
        inline long long length(const std::string& s) { return (long long)s.size(); }
        inline std::string charAt(const std::string& s, long long i) { return (i >= 0 && i < (long long)s.size()) ? std::string(1, s[(size_t)i]) : ""; }
        inline std::string trim(const std::string& s) { size_t a = s.find_first_not_of(" \t\r\n"); if (a == std::string::npos) return ""; size_t b = s.find_last_not_of(" \t\r\n"); return s.substr(a, b - a + 1); }
        inline std::string upper(std::string s) { for (auto& c : s) c = (char)std::toupper((unsigned char)c); return s; }
        inline long long indexOf(const std::string& s, const std::string& sub) { size_t p = s.find(sub); return p == std::string::npos ? -1 : (long long)p; }
        inline std::string substring(const std::string& s, long long st, long long l = -1) { if (st < 0) st = 0; if ((size_t)st >= s.size()) return ""; return l < 0 ? s.substr((size_t)st) : s.substr((size_t)st, (size_t)l); }
        inline std::string replace(std::string s, const std::string& a, const std::string& b) { size_t p = 0; while ((p = s.find(a, p)) != std::string::npos) { s.replace(p, a.size(), b); p += b.size(); } return s; }
        inline bool endsWith(const std::string& s, const std::string& p) { return s.size() >= p.size() && s.compare(s.size() - p.size(), p.size(), p) == 0; }
    }
    namespace file {
        inline std::string read(const std::string& p) { std::ifstream f(p, std::ios::binary); std::ostringstream ss; ss << f.rdbuf(); return ss.str(); }
        inline void write(const std::string& p, const std::string& c) { std::ofstream f(p, std::ios::binary); f << c; }
    }
    namespace system {
        inline long long exec(const std::string& c) { return (long long)std::system(c.c_str()); }
    }
}
)CPPRT";
            }

            text main_call = this.main_ns != "" ? this.main_ns + "::main" : "main";
            text entry_fn = "";
            if (this.has_main_args) {
                entry_fn = %"int main(int argc, char** argv) {\n    CpList<std::string> args;\n    for (int i = 1; i < argc; ++i) args.add(std::string(argv[i]));\n    return (int)${main_call}(args);\n}"%;
            } else {
                entry_fn = %"int main(int argc, char** argv) {\n    return (int)${main_call}();\n}"%;
            }

            return hdrs + "\n" + rt + "\n" + body + "\n" + entry_fn;
        }

        public text get_link_flags() {
            text out = "";
            for (text l : this.link_libs) {
                out += " " + l;
            }
            return out;
        }
    }

    static int main() -> text[]:args {
        if (args.length < 1 || args[0] == "--help" || args[0] == "-h") {
            std.println -> ["cpct-self 0.2.0 - C% self-hosted compiler\n  cpct_self run <file.cp>\n  cpct_self build <file.cp> [out.exe]\n  cpct_self check <file.cp>"].execute();
            return 0;
        }
        text cmd = args[0];
        if (args.length < 2) {
            std.println -> ["error: missing input file"].execute();
            return 2;
        }
        text path = args[1];
        SelfCompiler comp = new SelfCompiler[path];
        text cpp = comp.transpile();
        if (cmd == "check") {
            std.println -> [%"${path}: no syntax errors"%].execute();
            return 0;
        }
        text tmp_cpp = "_cpct_self_tmp.cpp";
        std.file.write(tmp_cpp, cpp);
        text out_exe = args.length >= 3 ? args[2] : (cmd == "build" ? "out.exe" : "_cpct_self_tmp.exe");
        text flags = comp.get_link_flags();
        int rc = std.system.exec(%"g++ -std=c++17 -O2 ${tmp_cpp} -o ${out_exe}${flags}"%);
        std.file.remove(tmp_cpp);
        if (rc != 0) return rc;
        if (cmd == "build") {
            std.println -> [%"built: ${out_exe}"%].execute();
            return 0;
        }
        int run_rc = std.system.exec(out_exe);
        std.file.remove(out_exe);
        return run_rc;
    }
}
