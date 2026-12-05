#!/usr/bin/env python3
"""Generate and check the per-stage public-API snapshots.

`api/stage-NN.txt` is a sorted list of the crate's public items with their
signatures, generated from source, and every stage's snapshot is a line-for-line
superset of the previous one.

Conventions in the crate (all live in `src/**`):

* `// @stage NN` immediately before a public item or an `impl` block declares
  the stage that introduces it. Trait methods and enum variants inherit the
  stage of their trait or enum; `impl` methods inherit the block's stage unless
  they carry their own marker.
* Private items need no marker and never appear in a snapshot.

Usage:
    python3 scripts/api_snapshot.py --check
    python3 scripts/api_snapshot.py --update
    python3 scripts/api_snapshot.py --print-stage 12

The script is std-only (Python 3.11+ for tomllib) and has no third-party
imports.
"""

from __future__ import annotations

import argparse
import dataclasses
import pathlib
import re
import sys
import tomllib

CRATE_ROOT = pathlib.Path(__file__).resolve().parents[1]
SRC_ROOT = CRATE_ROOT / "src"
API_ROOT = CRATE_ROOT / "api"

STAGE_RE = re.compile(r"^@stage\s+(\d{1,2})$")

MULTI_PUNCT = (
    "::",
    "->",
    "=>",
    "==",
    "!=",
    "<=",
    ">=",
    "&&",
    "||",
    "..",
    "+=",
    "-=",
    "*=",
    "/=",
    "%=",
    "&=",
    "|=",
    "^=",
)

STD_TRAITS = {
    "Default": "std::default::Default",
    "Display": "std::fmt::Display",
    "Drop": "std::ops::Drop",
    "Error": "std::error::Error",
    "From": "std::convert::From",
    "Iterator": "std::iter::Iterator",
}


@dataclasses.dataclass
class Token:
    text: str
    kind: str
    line: int


class SnapshotError(Exception):
    pass


def module_path(path: pathlib.Path) -> str:
    """The Rust module path of a source file, rooted at the crate name."""
    relative = path.relative_to(SRC_ROOT).with_suffix("")
    parts = list(relative.parts)
    if parts and parts[-1] == "mod":
        parts.pop()
    if parts == ["lib"]:
        return "minidb"
    return "::".join(["minidb", *parts])


def tokenize(text: str) -> tuple[list[Token], list[tuple[int, int]]]:
    tokens: list[Token] = []
    markers: list[tuple[int, int]] = []
    index = 0
    line = 1
    length = len(text)
    while index < length:
        char = text[index]
        if char == "\n":
            line += 1
            index += 1
            continue
        if char.isspace():
            index += 1
            continue
        if text.startswith("//", index):
            end = text.find("\n", index)
            if end == -1:
                end = length
            match = STAGE_RE.match(text[index + 2: end].strip())
            if match:
                markers.append((line, int(match.group(1))))
            index = end
            continue
        if text.startswith("/*", index):
            depth = 1
            index += 2
            while index < length and depth:
                if text.startswith("/*", index):
                    depth += 1
                    index += 2
                elif text.startswith("*/", index):
                    depth -= 1
                    index += 2
                else:
                    if text[index] == "\n":
                        line += 1
                    index += 1
            continue
        if char == '"':
            start_line = line
            index += 1
            while index < length:
                if text[index] == "\\":
                    index += 2
                    continue
                if text[index] == '"':
                    index += 1
                    break
                if text[index] == "\n":
                    line += 1
                index += 1
            tokens.append(Token('"…"', "string", start_line))
            continue
        if char == "'":
            match = re.match(r"'[A-Za-z_][A-Za-z0-9_]*", text[index:])
            if match and not text[index + len(match.group(0)):].startswith("'"):
                tokens.append(Token(match.group(0), "lifetime", line))
                index += len(match.group(0))
                continue
            start_line = line
            index += 1
            while index < length:
                if text[index] == "\\":
                    index += 2
                    continue
                if text[index] == "'":
                    index += 1
                    break
                if text[index] == "\n":
                    line += 1
                index += 1
            tokens.append(Token("'…'", "char", start_line))
            continue
        matched = next((p for p in MULTI_PUNCT if text.startswith(p, index)), None)
        if matched:
            tokens.append(Token(matched, "punct", line))
            index += len(matched)
            continue
        if char.isalnum() or char == "_":
            start = index
            while index < length and (text[index].isalnum() or text[index] == "_"):
                index += 1
            tokens.append(Token(text[start:index], "word", line))
            continue
        tokens.append(Token(char, "punct", line))
        index += 1
    return tokens, markers


def render(tokens: list[Token]) -> str:
    """Render a token slice as a stable, readable signature."""
    result = ""
    previous = ""
    for token in tokens:
        text = token.text
        if not result:
            result = text
        elif text in {",", ";", ":", "::", ")", "]", ">", "?", ".", "!", "(", "<"}:
            result += text
        elif previous in {"(", "[", "<", "::", ".", "&", "*", "#"}:
            result += text
        else:
            result += " " + text
        previous = text
    result = result.replace(",)", ")").replace(",>", ">").replace(",}", "}")
    return result.strip().rstrip(",")


def matching(tokens: list[Token], index: int) -> int:
    pairs = {"(": ")", "[": "]", "{": "}", "<": ">"}
    opening = tokens[index].text
    closing = pairs[opening]
    depth = 0
    for position in range(index, len(tokens)):
        text = tokens[position].text
        if text == opening:
            depth += 1
        elif text == closing:
            depth -= 1
            if depth == 0:
                return position
    raise SnapshotError(f"unclosed {opening} at line {tokens[index].line}")


def split_top(tokens: list[Token], separator: str = ",") -> list[list[Token]]:
    pieces: list[list[Token]] = []
    current: list[Token] = []
    depth = 0
    for token in tokens:
        if token.text in {"(", "[", "{", "<"}:
            depth += 1
        elif token.text in {")", "]", "}", ">"}:
            depth -= 1
        if token.text == separator and depth == 0:
            pieces.append(current)
            current = []
        else:
            current.append(token)
    if current:
        pieces.append(current)
    return [piece for piece in pieces if piece]


def strip_attributes(tokens: list[Token]) -> list[Token]:
    index = 0
    while index < len(tokens) and tokens[index].text == "#":
        probe = index + 1
        if probe < len(tokens) and tokens[probe].text == "!":
            probe += 1
        if probe < len(tokens) and tokens[probe].text == "[":
            index = matching(tokens, probe) + 1
            continue
        break
    return tokens[index:]


def is_public(tokens: list[Token]) -> bool:
    if not tokens or tokens[0].text != "pub":
        return False
    if len(tokens) > 1 and tokens[1].text == "(":
        return False
    return True


def drop_visibility(tokens: list[Token]) -> list[Token]:
    if tokens and tokens[0].text == "pub":
        if len(tokens) > 1 and tokens[1].text == "(":
            return tokens
        return tokens[1:]
    return tokens


class Markers:
    def __init__(self, markers: list[tuple[int, int]], path: pathlib.Path):
        self.path = path
        self.entries = sorted(markers)
        self.used: set[tuple[int, int]] = set()

    def take(self, line: int, block_stage: int | None = None) -> int:
        candidates = [
            entry for entry in self.entries if entry not in self.used and entry[0] < line
        ]
        if candidates:
            entry = candidates[-1]
            self.used.add(entry)
            return entry[1]
        if block_stage is not None:
            return block_stage
        raise SnapshotError(
            f"{self.path}:{line}: public item has no preceding `// @stage NN`"
        )

    def leftovers(self) -> list[tuple[int, int]]:
        return [entry for entry in self.entries if entry not in self.used]


class Parser:
    def __init__(
        self,
        path: pathlib.Path,
        tokens: list[Token],
        markers: Markers,
        traits: dict[str, str],
    ):
        self.path = path
        self.tokens = tokens
        self.markers = markers
        self.module = module_path(path)
        self.staged: list[tuple[int, str]] = []
        self.traits = dict(traits)

    # -- helpers ---------------------------------------------------------
    def qualify(self, name: str) -> str:
        return f"{self.module}::{name}"

    def emit(self, stage: int, line: str) -> None:
        self.staged.append((stage, line))

    def trait_path(self, tokens: list[Token]) -> str:
        if not tokens:
            return ""
        text = render(tokens)
        last = tokens[-1].text
        if "::" in text:
            return STD_TRAITS.get(last, text)
        return self.traits.get(tokens[0].text, STD_TRAITS.get(tokens[0].text, text))

    def skip_attribute(self, index: int) -> int:
        probe = index + 1
        if probe < len(self.tokens) and self.tokens[probe].text == "!":
            probe += 1
        if probe < len(self.tokens) and self.tokens[probe].text == "[":
            return matching(self.tokens, probe) + 1
        return index + 1

    def find_statement_end(self, index: int) -> int:
        depth = 0
        while index < len(self.tokens):
            text = self.tokens[index].text
            if text in {"(", "[", "{"}:
                depth += 1
            elif text in {")", "]", "}"}:
                depth -= 1
            elif text == ";" and depth == 0:
                return index
            index += 1
        raise SnapshotError(f"{self.path}: unterminated declaration")

    def find_body(self, index: int) -> tuple[int | None, int]:
        depth = 0
        while index < len(self.tokens):
            text = self.tokens[index].text
            if text in {"(", "["}:
                depth += 1
            elif text in {")", "]"}:
                depth -= 1
            elif text == "{" and depth == 0:
                return index, index
            elif text == ";" and depth == 0:
                return None, index
            index += 1
        raise SnapshotError(f"{self.path}: unterminated declaration")

    def take_name(self, tokens: list[Token]) -> tuple[str, list[Token]]:
        for position, token in enumerate(tokens):
            if token.kind == "word":
                generics: list[Token] = []
                if position + 1 < len(tokens) and tokens[position + 1].text == "<":
                    end = matching(tokens, position + 1)
                    generics = tokens[position + 1: end + 1]
                return token.text, generics
        raise SnapshotError(f"{self.path}: declaration without a name")

    def signature_end(self, tokens: list[Token], index: int) -> int:
        depth = 0
        while index < len(tokens):
            text = tokens[index].text
            if text in {"(", "["}:
                depth += 1
            elif text in {")", "]"}:
                depth -= 1
            elif text in {"{", ";"} and depth == 0:
                return index
            index += 1
        raise SnapshotError(f"{self.path}: unterminated function")

    # -- item parsing ----------------------------------------------------
    def parse(self) -> None:
        self.parse_scope(0, len(self.tokens), block_stage=None, type_path=None, trait="")
        leftovers = self.markers.leftovers()
        if leftovers:
            lines = ", ".join(str(line) for line, _ in leftovers)
            raise SnapshotError(f"{self.path}: unused stage marker(s) on line(s) {lines}")

    def parse_scope(
        self,
        start: int,
        end: int,
        block_stage: int | None,
        type_path: str | None,
        trait: str,
    ) -> None:
        index = start
        while index < end:
            if self.tokens[index].text == "#":
                index = self.skip_attribute(index)
                continue
            item_start = index
            public = bool(trait)
            if self.tokens[index].text == "pub":
                public = True
                index += 1
                if index < end and self.tokens[index].text == "(":
                    public = False
                    index = matching(self.tokens, index) + 1
            while index < end and self.tokens[index].text in {"unsafe", "async", "extern"}:
                index += 1
            if index >= end:
                break
            keyword = self.tokens[index]
            if keyword.text == "impl":
                index = self.parse_impl(index)
                continue
            if not public:
                index = self.skip_item(index)
                continue
            stage = self.markers.take(self.tokens[item_start].line, block_stage)
            if type_path is not None and keyword.text in {"type", "const", "static"}:
                index = self.skip_item(index)
                continue
            if keyword.text == "mod":
                index = self.parse_mod(index, stage)
            elif keyword.text == "use":
                index = self.parse_use(index, stage)
            elif keyword.text in {"const", "static"}:
                index = self.parse_const(index, stage)
            elif keyword.text == "type":
                index = self.parse_type(index, stage)
            elif keyword.text == "struct":
                index = self.parse_struct(index, stage)
            elif keyword.text == "enum":
                index = self.parse_enum(index, stage)
            elif keyword.text == "trait":
                index = self.parse_trait(index, stage)
            elif keyword.text == "fn":
                index = self.parse_fn(index, stage, type_path)
            else:
                index = self.skip_item(index)

    def skip_item(self, index: int) -> int:
        body, terminator = self.find_body(index)
        if body is not None:
            return matching(self.tokens, body) + 1
        return terminator + 1

    def parse_mod(self, index: int, stage: int) -> int:
        name, _ = self.take_name(self.tokens[index + 1:])
        self.emit(stage, f"mod {self.module}::{name}")
        return self.find_statement_end(index) + 1

    def parse_use(self, index: int, stage: int) -> int:
        semicolon = self.find_statement_end(index)
        rendered = render(self.tokens[index + 1: semicolon])
        rendered = rendered.replace("{ ", "{").replace(" }", "}")
        self.emit(stage, f"use {rendered}")
        return semicolon + 1

    def parse_const(self, index: int, stage: int) -> int:
        semicolon = self.find_statement_end(index)
        body = self.tokens[index: semicolon]
        name, _ = self.take_name(body[1:])
        rendered = render(body).replace(name, self.qualify(name), 1)
        self.emit(stage, f"{rendered};")
        return semicolon + 1

    def parse_type(self, index: int, stage: int) -> int:
        semicolon = self.find_statement_end(index)
        body = self.tokens[index: semicolon]
        name, generics = self.take_name(body[1:])
        position = 1
        while body[position].text != name:
            position += 1
        position += 1
        if position < len(body) and body[position].text == "<":
            position = matching(body, position) + 1
        if position < len(body) and body[position].text == "=":
            position += 1
        self.emit(
            stage,
            f"type {self.qualify(name)}{render(generics)} = "
            f"{render(body[position:])};",
        )
        return semicolon + 1

    def parse_struct(self, index: int, stage: int) -> int:
        body_open, terminator = self.find_body(index + 1)
        header_tokens = self.tokens[index + 1: body_open if body_open is not None else terminator]
        name, generics = self.take_name(header_tokens)
        qualified = self.qualify(name)
        generic_text = render(generics)
        if body_open is None:
            paren = next(
                (position for position, token in enumerate(header_tokens) if token.text == "("),
                None,
            )
            if paren is not None and header_tokens[-1].text == ")":
                fields = split_top(header_tokens[paren + 1: -1])
                public_fields = [
                    render(drop_visibility(field[1:]))
                    for field in fields
                    if is_public(field)
                ]
                if public_fields:
                    self.emit(
                        stage,
                        f"struct {qualified}{generic_text}({', '.join(public_fields)})",
                    )
                    return terminator + 1
            self.emit(stage, f"struct {qualified}{generic_text}")
            return terminator + 1
        close = matching(self.tokens, body_open)
        public_fields: list[str] = []
        for field in split_top(self.tokens[body_open + 1: close]):
            field = strip_attributes(field)
            if not is_public(field):
                continue
            rest = drop_visibility(field)
            if len(rest) >= 3 and rest[1].text == ":":
                public_fields.append(f"{rest[0].text}: {render(rest[2:])}")
        if public_fields:
            self.emit(
                stage,
                f"struct {qualified}{generic_text} {{ {', '.join(public_fields)} }}",
            )
        else:
            self.emit(stage, f"struct {qualified}{generic_text}")
        return close + 1

    def parse_enum(self, index: int, stage: int) -> int:
        body_open, _ = self.find_body(index + 1)
        if body_open is None:
            raise SnapshotError(f"{self.path}: enum without a body")
        name, generics = self.take_name(self.tokens[index + 1: body_open])
        close = matching(self.tokens, body_open)
        variants = [
            render(strip_attributes(variant))
            for variant in split_top(self.tokens[body_open + 1: close])
            if strip_attributes(variant)
        ]
        self.emit(
            stage,
            f"enum {self.qualify(name)}{render(generics)} {{ {', '.join(variants)} }}",
        )
        return close + 1

    def parse_trait(self, index: int, stage: int) -> int:
        body_open, _ = self.find_body(index + 1)
        if body_open is None:
            raise SnapshotError(f"{self.path}: trait without a body")
        header = self.tokens[index + 1: body_open]
        name, _ = self.take_name(header)
        path = self.qualify(name)
        self.emit(stage, f"trait {render(header).replace(name, path, 1)}")
        close = matching(self.tokens, body_open)
        body = self.tokens[body_open + 1: close]
        position = 0
        while position < len(body):
            if body[position].text == "#":
                position = self.skip_attribute_in(body, position)
                continue
            if body[position].text == "fn":
                end = self.signature_end(body, position)
                self.emit(stage, self.fn_signature(body[position:end], path, True))
                position = end + 1
                if end < len(body) and body[end].text == "{":
                    position = matching(body, end) + 1
                continue
            position += 1
        return close + 1

    def parse_impl(self, index: int) -> int:
        body_open, _ = self.find_body(index + 1)
        if body_open is None:
            raise SnapshotError(f"{self.path}: impl without a body")
        header = self.tokens[index + 1: body_open]
        stage = self.markers.take(self.tokens[index].line)
        depth = 0
        for_index = None
        for position, token in enumerate(header):
            if token.text in {"<", "("}:
                depth += 1
            elif token.text in {">", ")"}:
                depth -= 1
            elif token.text == "for" and depth == 0:
                for_index = position
                break
        trait_tokens = header[:for_index] if for_index is not None else None
        type_tokens = header[for_index + 1:] if for_index is not None else header
        type_name = next(
            (token.text for token in type_tokens if token.kind == "word")
        )
        type_path = self.qualify(type_name)
        trait_path = ""
        if trait_tokens:
            trait_path = self.trait_path(trait_tokens)
            self.emit(stage, f"impl {trait_path} for {type_path}")
        close = matching(self.tokens, body_open)
        self.parse_scope(
            body_open + 1,
            close,
            block_stage=stage,
            type_path=type_path,
            trait=trait_path,
        )
        return close + 1

    def parse_fn(self, index: int, stage: int, type_path: str | None) -> int:
        end = self.signature_end(self.tokens, index)
        owner = type_path or self.module
        self.emit(stage, self.fn_signature(self.tokens[index:end], owner, type_path is not None))
        if self.tokens[end].text == "{":
            return matching(self.tokens, end) + 1
        return end + 1

    def fn_signature(self, tokens: list[Token], owner: str, is_method: bool) -> str:
        body = drop_visibility(tokens)
        fn_index = next(i for i, token in enumerate(body) if token.text == "fn")
        signature = body[fn_index:]
        name_position = next(
            i for i, token in enumerate(signature) if token.kind == "word" and i > 0
        )
        name = signature[name_position].text
        generics: list[Token] = []
        if name_position + 1 < len(signature) and signature[name_position + 1].text == "<":
            end = matching(signature, name_position + 1)
            generics = signature[name_position + 1: end + 1]
        paren = name_position + 1 + len(generics)
        prefix = "method" if is_method else "fn"
        return f"{prefix} {owner}::{name}{render(generics)}{render(signature[paren:])}"

    def skip_attribute_in(self, tokens: list[Token], index: int) -> int:
        probe = index + 1
        if probe < len(tokens) and tokens[probe].text == "!":
            probe += 1
        if probe < len(tokens) and tokens[probe].text == "[":
            return matching(tokens, probe) + 1
        return index + 1


def build_snapshots() -> dict[int, list[str]]:
    stages_data = tomllib.loads((CRATE_ROOT / "stages.toml").read_text())
    stage_numbers = [stage["number"] for stage in stages_data["stage"]]
    files = sorted(SRC_ROOT.rglob("*.rs"))
    traits: dict[str, str] = {}
    tokenized: dict[pathlib.Path, tuple[list[Token], list[tuple[int, int]]]] = {}
    for path in files:
        tokens, markers = tokenize(path.read_text())
        tokenized[path] = (tokens, markers)
        module = module_path(path)
        for index, token in enumerate(tokens):
            if token.text != "trait":
                continue
            for probe in range(index + 1, min(index + 4, len(tokens))):
                if tokens[probe].kind == "word":
                    traits[tokens[probe].text] = f"{module}::{tokens[probe].text}"
                    break
    staged: list[tuple[int, str]] = []
    for path in files:
        tokens, markers = tokenized[path]
        parser = Parser(path, tokens, Markers(markers, path), traits)
        parser.parse()
        staged.extend(parser.staged)
    return {
        number: sorted({line for stage, line in staged if stage <= number})
        for number in stage_numbers
    }


def check(snapshots: dict[int, list[str]]) -> int:
    failures: list[str] = []
    previous: list[str] = []
    for number, expected in snapshots.items():
        path = API_ROOT / f"stage-{number:02d}.txt"
        if not path.exists():
            failures.append(f"{path.relative_to(CRATE_ROOT)} is missing")
            continue
        actual = path.read_text().splitlines()
        if actual != expected:
            failures.append(
                f"{path.relative_to(CRATE_ROOT)} is out of date; run "
                "`python3 scripts/api_snapshot.py --update`"
            )
            for line in sorted(set(expected) - set(actual))[:10]:
                failures.append(f"  missing: {line}")
            for line in sorted(set(actual) - set(expected))[:10]:
                failures.append(f"  unexpected: {line}")
        if not set(previous).issubset(actual):
            failures.append(
                f"{path.relative_to(CRATE_ROOT)} is not a superset of the previous stage"
            )
            for line in sorted(set(previous) - set(actual))[:10]:
                failures.append(f"  regressed: {line}")
        previous = actual
    if failures:
        for failure in failures:
            print(f"api_snapshot: {failure}", file=sys.stderr)
        return 1
    print(f"api_snapshot: OK ({len(snapshots)} stages)")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--check", action="store_true")
    group.add_argument("--update", action="store_true")
    group.add_argument("--print-stage", type=int)
    args = parser.parse_args()
    try:
        snapshots = build_snapshots()
    except SnapshotError as error:
        print(f"api_snapshot: {error}", file=sys.stderr)
        return 1
    if args.print_stage is not None:
        if args.print_stage not in snapshots:
            print(f"api_snapshot: unknown stage {args.print_stage}", file=sys.stderr)
            return 1
        for line in snapshots[args.print_stage]:
            print(line)
        return 0
    if args.update:
        API_ROOT.mkdir(exist_ok=True)
        for number, lines in snapshots.items():
            (API_ROOT / f"stage-{number:02d}.txt").write_text("\n".join(lines) + "\n")
        print(f"api_snapshot: wrote {len(snapshots)} snapshots under {API_ROOT}")
        return 0
    return check(snapshots)


if __name__ == "__main__":
    raise SystemExit(main())
