import Puzzle.Headings
import Puzzle.Include

/-!
# `puzzle-model`: the executable models, for the Rust differential tests

`puzzle-model sections` and `puzzle-model include` read cases on standard input
and write one result per case. A text is written as its code points in decimal,
joined by commas, or `-` when empty, so that no text needs escaping.

* `sections`: a case is `C <mode 0-3> <depth> <style 0|1> <n>` and `n` lines
  `<level> <line>`. The result is one line per heading: `N` when it stays as
  written, or `S <new line>`.
* `include`: a case is `I <n>` and `n` lines `<name> <content>`; the entry is
  `index.md`. The result is `OK <text> <input>...`, or `ERR <k>` and `k` lines
  `D <code> <line> <file> <chain>...` with code `cycle` or `not-found`.
-/

open Puzzle

def encode (s : List Char) : String :=
  if s.isEmpty then "-" else ",".intercalate (s.map fun c => toString c.toNat)

def decode (t : String) : Option (List Char) :=
  if t == "-" then some []
  else (t.splitOn ",").mapM fun n => n.toNat?.map Char.ofNat

def words (line : String) : List String := (line.splitOn " ").filter (· ≠ "")

partial def readLines (h : IO.FS.Stream) (acc : Array String) : IO (Array String) := do
  let line ← h.getLine
  if line.isEmpty then return acc
  readLines h (acc.push (line.dropEndWhile '\n').toString)

def fail {α} (msg : String) : IO α := throw (IO.userError msg)

def mode : Nat → Option Headings.Mode
  | 0 => some .keep
  | 1 => some .add
  | 2 => some .update
  | 3 => some .remove
  | _ => none

partial def runSections (lines : List String) : IO (List String) := do
  match lines with
  | [] => return []
  | header :: rest =>
    let some (m, depth, style, n) :=
        match words header with
        | ["C", m, d, s, n] => do
          let m ← mode (← m.toNat?)
          let style ← match s with
            | "0" => some Headings.Style.dotted
            | "1" => some .plain
            | _ => none
          pure (m, ← d.toNat?, style, ← n.toNat?)
        | _ => none
      | fail s!"bad case header: {header}"
    let some hs := (rest.take n).mapM fun l =>
        match words l with
        | [level, text] => do pure (← level.toNat?, ← decode text)
        | _ => none
      | fail s!"bad heading after: {header}"
    let out := (Headings.plan m depth style hs).map fun
      | none => "N"
      | some new => s!"S {encode new}"
    return out ++ (← runSections (rest.drop n))

partial def runInclude (lines : List String) : IO (List String) := do
  match lines with
  | [] => return []
  | header :: rest =>
    let some n := match words header with
        | ["I", n] => n.toNat?
        | _ => none
      | fail s!"bad case header: {header}"
    let some fs := (rest.take n).mapM fun l =>
        match words l with
        | [name, content] => do pure (← decode name, ← decode content)
        | _ => none
      | fail s!"bad file after: {header}"
    let out := match Include.assemble fs "index.md".toList with
      | .ok (text, inputs) => [" ".intercalate ("OK" :: encode text :: inputs.map encode)]
      | .error diags =>
        s!"ERR {diags.length}" :: diags.map fun d =>
          let code := match d.code with
            | .cycle => "cycle"
            | .notFound => "not-found"
          " ".intercalate (["D", code, toString d.line, encode d.file] ++ d.chain.map encode)
    return out ++ (← runInclude (rest.drop n))

def main (args : List String) : IO UInt32 := do
  let lines := (← readLines (← IO.getStdin) #[]).toList
  let out ← match args with
    | ["sections"] => runSections lines
    | ["include"] => runInclude lines
    | _ => fail "usage: puzzle-model sections|include < cases"
  let stdout ← IO.getStdout
  for l in out do
    stdout.putStrLn l
  return 0
