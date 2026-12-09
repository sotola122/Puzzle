import Puzzle.Include

/-!
# Include expansion: cycles and depth-first order

* `cycle_iff`: the expansion reports a circular include exactly when some chain
  of includes from the entry visits a file twice.
* `assemble_ok`: when the expansion succeeds, its text is the depth-first
  splice of the files (each include line replaced by the trimmed text of the
  file it names, recursively) and the files read are the depth-first preorder
  of the include tree, first occurrences only.
-/

namespace Puzzle.Include

open Puzzle

/-! ## The include graph -/

/-- The file an include line names, when the line is outside fences. -/
def lineTarget (st : Option Open) (line : List Char) : Option (List Char) :=
  match (fenceStep st line).1, includeTarget line with
  | .outside, some t => some t
  | _, _ => none

/-- The files the include lines of `ls` name, in order. -/
def targets : List (List Char) → Option Open → List (List Char)
  | [], _ => []
  | line :: ls, st => (lineTarget st line).toList ++ targets ls (fenceStep st line).2

/-- The files that the file `f` includes, in order. A missing file includes none. -/
def edges (fs : Files) (f : List Char) : List (List Char) :=
  match lookup fs f with
  | none => []
  | some c => targets (fileLines c) none

/-- A chain of includes: each file includes the next. -/
def IsWalk (fs : Files) : List (List Char) → Prop
  | [] => True
  | [_] => True
  | a :: b :: r => b ∈ edges fs a ∧ IsWalk fs (b :: r)

theorem isWalk_snoc (fs : Files) {a b : List Char} (hb : b ∈ edges fs a) :
    ∀ (l : List (List Char)), IsWalk fs (l ++ [a]) → IsWalk fs (l ++ [a] ++ [b])
  | [], _ => ⟨hb, trivial⟩
  | [_], h => ⟨h.1, hb, trivial⟩
  | _ :: y :: l, h => ⟨h.1, isWalk_snoc fs hb (y :: l) h.2⟩

theorem expandLines_cons (fs : Files) (stack : List (List Char)) (cur line : List Char)
    (ls : List (List Char)) (lno : Nat) (st : Option Open) :
    expandLines fs stack cur (line :: ls) lno st =
      Out.append
        (match lineTarget st line with
         | some t =>
           { expandFile fs stack (cur, lno) t with
             lines := [] :: trimBlank (expandFile fs stack (cur, lno) t).lines ++ [[]] }
         | none => { lines := [line], diags := [], trace := [] })
        (expandLines fs stack cur ls (lno + 1) (fenceStep st line).2) := by
  rw [expandLines]
  unfold lineTarget
  generalize fenceStep st line = r
  obtain ⟨kind, st'⟩ := r
  cases kind <;> cases includeTarget line <;> rfl

theorem targets_cons (st : Option Open) (line : List Char) (ls : List (List Char)) :
    targets (line :: ls) st = (lineTarget st line).toList ++ targets ls (fenceStep st line).2 :=
  rfl

@[simp] theorem append_diags (a b : Out) : (Out.append a b).diags = a.diags ++ b.diags := rfl
@[simp] theorem append_lines (a b : Out) : (Out.append a b).lines = a.lines ++ b.lines := rfl
@[simp] theorem append_trace (a b : Out) : (Out.append a b).trace = a.trace ++ b.trace := rfl

theorem edges_of_lookup {fs : Files} {p c : List Char} (h : lookup fs p = some c) :
    edges fs p = targets (fileLines c) none := by
  simp [edges, h]

/-! ## Cycles -/

theorem head_snoc (stack : List (List Char)) (p t : List Char) :
    ((p :: stack).reverse ++ [t]).head? = (stack.reverse ++ [p]).head? := by
  rw [List.reverse_cons, List.append_assoc]
  generalize stack.reverse = l
  cases l <;> rfl

/-- A reported cycle is a chain of includes from the entry that visits a file twice. -/
theorem cycle_sound (fs : Files) : ∀ (n : Nat) (stack : List (List Char))
    (at_ : List Char × Nat) (p : List Char), free fs stack < n →
    IsWalk fs (stack.reverse ++ [p]) →
    ∀ d ∈ (expandFile fs stack at_ p).diags, d.code = .cycle →
      ∃ w, IsWalk fs w ∧ w.head? = (stack.reverse ++ [p]).head? ∧ ¬ w.Nodup
  | 0, _, _, _, hn, _ => absurd hn (Nat.not_lt_zero _)
  | n + 1, stack, at_, p, hn, hw => by
    rw [expandFile]
    split
    · rename_i hp
      intro d _ _
      refine ⟨stack.reverse ++ [p], hw, rfl, fun hn => ?_⟩
      rw [List.nodup_append] at hn
      exact hn.2.2 p (List.mem_reverse.mpr hp) p (by simp) rfl
    · rename_i hp
      split
      · intro d hd hc
        simp at hd
        rw [hd] at hc
        cases hc
      · rename_i content hl
        simp only [append_diags, List.nil_append]
        have key : ∀ (ls : List (List Char)) (lno : Nat) (st : Option Open),
            (∀ t ∈ targets ls st, t ∈ edges fs p) →
            ∀ d ∈ (expandLines fs (p :: stack) p ls lno st).diags, d.code = .cycle →
              ∃ w, IsWalk fs w ∧ w.head? = (stack.reverse ++ [p]).head? ∧ ¬ w.Nodup := by
          intro ls
          induction ls with
          | nil => intro _ _ _ d hd; simp [expandLines] at hd
          | cons line ls ih =>
            intro lno st ht d hd hc
            rw [expandLines_cons] at hd
            simp only [append_diags, List.mem_append] at hd
            rcases hd with hd | hd
            · cases hlt : lineTarget st line with
              | none => simp [hlt] at hd
              | some t =>
                simp only [hlt] at hd
                have hedge : t ∈ edges fs p := ht t (by simp [targets_cons, hlt])
                have hw' : IsWalk fs ((p :: stack).reverse ++ [t]) := by
                  simpa using isWalk_snoc fs hedge (stack.reverse) hw
                obtain ⟨w, hw1, hw2, hw3⟩ := cycle_sound fs n (p :: stack) (p, lno) t
                  (by have := free_lt hl hp; omega) hw' d hd hc
                refine ⟨w, hw1, ?_, hw3⟩
                rw [hw2, head_snoc]
            · exact ih (lno + 1) _ (fun t h => ht t (by simp [targets_cons, h])) d hd hc
        exact key _ 1 none (fun t h => by rwa [edges_of_lookup hl])

/-- The diagnostics of an included file are diagnostics of the including file. -/
theorem diags_of_target (fs : Files) (stack : List (List Char)) (cur : List Char) :
    ∀ (ls : List (List Char)) (lno : Nat) (st : Option Open) (t : List Char),
      t ∈ targets ls st → ∃ lno', ∀ d ∈ (expandFile fs stack (cur, lno') t).diags,
        d ∈ (expandLines fs stack cur ls lno st).diags
  | [], _, _, _, h => by simp [targets] at h
  | line :: ls, lno, st, t, h => by
    rw [targets_cons] at h
    rw [expandLines_cons]
    simp only [List.mem_append] at h
    rcases h with h | h
    · cases hlt : lineTarget st line with
      | none => simp [hlt] at h
      | some t' =>
        simp only [hlt, Option.toList_some, List.mem_singleton] at h
        subst h
        exact ⟨lno, fun d hd => by simp [hd]⟩
    · obtain ⟨lno', h'⟩ := diags_of_target fs stack cur ls (lno + 1) _ t h
      exact ⟨lno', fun d hd => by simp [h' d hd]⟩

/-- A chain of includes that visits a file twice is reported as a cycle. -/
theorem cycle_complete (fs : Files) : ∀ (n : Nat) (stack : List (List Char))
    (at_ : List Char × Nat) (p : List Char) (w : List (List Char)),
    free fs stack < n → stack.Nodup → IsWalk fs (p :: w) → ¬ (stack.reverse ++ p :: w).Nodup →
    ∃ d ∈ (expandFile fs stack at_ p).diags, d.code = .cycle
  | 0, _, _, _, _, hn, _, _, _ => absurd hn (Nat.not_lt_zero _)
  | n + 1, stack, at_, p, w, hn, hnd, hw, hrep => by
    rw [expandFile]
    split
    · exact ⟨⟨.cycle, at_.1, at_.2, stack.reverse ++ [p]⟩, by simp, rfl⟩
    · rename_i hp
      cases w with
      | nil =>
        exfalso
        apply hrep
        rw [List.nodup_append]
        refine ⟨(List.reverse_perm stack).nodup_iff.mpr hnd, by simp, ?_⟩
        intro a ha b hb e
        simp only [List.mem_singleton] at hb
        subst hb e
        exact hp (List.mem_reverse.mp ha)
      | cons q w' =>
        have hq : q ∈ edges fs p := hw.1
        split
        · rename_i hl
          simp [edges, hl] at hq
        · rename_i content hl
          rw [edges_of_lookup hl] at hq
          obtain ⟨lno', hsub⟩ := diags_of_target fs (p :: stack) p _ 1 none q hq
          have hrep' : ¬ ((p :: stack).reverse ++ q :: w').Nodup := by simpa using hrep
          obtain ⟨d, hd, hc⟩ := cycle_complete fs n (p :: stack) (p, lno') q w'
            (by have := free_lt hl hp; omega) (List.nodup_cons.mpr ⟨hp, hnd⟩) hw.2 hrep'
          exact ⟨d, by simp [hsub d hd], hc⟩

/-- The expansion reports a circular include exactly when some chain of includes
from the entry visits a file twice. -/
theorem cycle_iff (fs : Files) (entry : List Char) :
    (∃ d ∈ (expandFile fs [] ([], 0) entry).diags, d.code = .cycle) ↔
      ∃ w, IsWalk fs w ∧ w.head? = some entry ∧ ¬ w.Nodup := by
  constructor
  · rintro ⟨d, hd, hc⟩
    obtain ⟨w, h1, h2, h3⟩ := cycle_sound fs (free fs [] + 1) [] ([], 0) entry (by omega)
      (by simp [IsWalk]) d hd hc
    exact ⟨w, h1, by simpa using h2, h3⟩
  · rintro ⟨w, h1, h2, h3⟩
    cases w with
    | nil => simp at h2
    | cons a w' =>
      simp only [List.head?_cons, Option.some.injEq] at h2
      subst h2
      exact cycle_complete fs (free fs [] + 1) [] ([], 0) a w' (by omega) List.nodup_nil h1
        (by simpa using h3)

/-- `assemble` fails with a circular include exactly when some chain of includes
from the entry visits a file twice. -/
theorem assemble_cycle_iff (fs : Files) (entry : List Char) :
    (∃ ds, assemble fs entry = .error ds ∧ ∃ d ∈ ds, d.code = .cycle) ↔
      ∃ w, IsWalk fs w ∧ w.head? = some entry ∧ ¬ w.Nodup := by
  rw [← cycle_iff]
  simp only [assemble]
  constructor
  · rintro ⟨ds, h, hd⟩
    split at h
    · cases h
    · cases h
      exact hd
  · rintro ⟨d, hd, hc⟩
    refine ⟨_, ?_, d, hd, hc⟩
    have : (expandFile fs [] ([], 0) entry).diags.isEmpty = false := by
      cases h : (expandFile fs [] ([], 0) entry).diags with
      | nil => rw [h] at hd; simp at hd
      | cons _ _ => rfl
    simp [this]

/-! ## Depth-first order -/

/-- The lines `ls` with each include line replaced by a blank line, the
expansion `f` of the file it names without the blank lines around it, and a
blank line. -/
def spliceWith (f : List Char → List (List Char)) :
    List (List Char) → Option Open → List (List Char)
  | [], _ => []
  | line :: ls, st =>
    (match lineTarget st line with
     | some t => [] :: trimBlank (f t) ++ [[]]
     | none => [line]) ++ spliceWith f ls (fenceStep st line).2

/-- The lines of the file `p` with its includes expanded `n` deep. -/
def splice (fs : Files) : Nat → List Char → List (List Char)
  | 0, _ => []
  | n + 1, p =>
    match lookup fs p with
    | none => []
    | some c => spliceWith (splice fs n) (fileLines c) none

/-- The files of the include tree below `p`, `n` deep, in depth-first preorder. -/
def preorder (fs : Files) : Nat → List Char → List (List Char)
  | 0, _ => []
  | n + 1, p => p :: (edges fs p).flatMap (preorder fs n)

theorem expandFile_some {fs : Files} {stack : List (List Char)} {at_ : List Char × Nat}
    {p c : List Char} (hp : p ∉ stack) (hl : lookup fs p = some c) :
    expandFile fs stack at_ p = Out.append { lines := [], diags := [], trace := [p] }
      (expandLines fs (p :: stack) p (fileLines c) 1 none) := by
  rw [expandFile]
  simp only [hp, ↓reduceDIte]
  split <;> simp_all

theorem expand_ok (fs : Files) : ∀ (n : Nat) (stack : List (List Char)) (at_ : List Char × Nat)
    (p : List Char), free fs stack < n → (expandFile fs stack at_ p).diags = [] →
    (expandFile fs stack at_ p).lines = splice fs n p ∧
      (expandFile fs stack at_ p).trace = preorder fs n p
  | 0, _, _, _, hn, _ => absurd hn (Nat.not_lt_zero _)
  | n + 1, stack, at_, p, hn, hd => by
    by_cases hp : p ∈ stack
    · rw [expandFile] at hd
      simp only [hp, ↓reduceDIte] at hd
      simp at hd
    · cases hl : lookup fs p with
      | none =>
        exfalso
        rw [expandFile] at hd
        simp only [hp, ↓reduceDIte] at hd
        split at hd <;> simp_all
      | some c =>
        rw [expandFile_some hp hl] at hd ⊢
        simp only [append_diags, List.nil_append] at hd
        simp only [append_lines, append_trace, List.nil_append, List.singleton_append]
        have hn' : free fs (p :: stack) < n := by have := free_lt hl hp; omega
        have key : ∀ (ls : List (List Char)) (lno : Nat) (st : Option Open),
            (expandLines fs (p :: stack) p ls lno st).diags = [] →
            (expandLines fs (p :: stack) p ls lno st).lines = spliceWith (splice fs n) ls st ∧
            (expandLines fs (p :: stack) p ls lno st).trace =
              (targets ls st).flatMap (preorder fs n) := by
          intro ls
          induction ls with
          | nil => intro _ _ _; simp [expandLines, spliceWith, targets]
          | cons line ls ih =>
            intro lno st hd
            rw [expandLines_cons] at hd ⊢
            simp only [append_diags, List.append_eq_nil_iff] at hd
            obtain ⟨ih1, ih2⟩ := ih (lno + 1) _ hd.2
            simp only [append_lines, append_trace, spliceWith, targets_cons, List.flatMap_append,
              ih1, ih2]
            cases hlt : lineTarget st line with
            | none => simp
            | some t =>
              simp only [hlt] at hd ⊢
              obtain ⟨e1, e2⟩ := expand_ok fs n (p :: stack) (p, lno) t hn' hd.1
              simp [e1, e2]
        obtain ⟨k1, k2⟩ := key _ 1 none hd
        refine ⟨?_, ?_⟩
        · rw [k1]
          simp [splice, hl]
        · rw [k2]
          simp [preorder, edges, hl]

theorem free_nil (fs : Files) : free fs [] = fs.length := by
  simp only [free]
  induction fs <;> simp_all

/-- When `assemble` succeeds, its text is the depth-first splice of the files and
the files it read are the depth-first preorder of the include tree, first
occurrences only, for any depth larger than the number of files. -/
theorem assemble_ok {fs : Files} {entry text : List Char} {inputs : List (List Char)}
    (h : assemble fs entry = .ok (text, inputs)) (n : Nat) (hn : fs.length < n) :
    text = ['\n'].intercalate (splice fs n entry) ∧
      inputs = firstOccurrences [] (preorder fs n entry) := by
  simp only [assemble] at h
  split at h
  · rename_i he
    simp only [Except.ok.injEq, Prod.mk.injEq] at h
    obtain ⟨rfl, rfl⟩ := h
    have hd : (expandFile fs [] ([], 0) entry).diags = [] := by
      simpa [List.isEmpty_iff] using he
    obtain ⟨e1, e2⟩ := expand_ok fs n [] ([], 0) entry (by rw [free_nil]; exact hn) hd
    exact ⟨by rw [e1], by rw [e2]⟩
  · cases h

end Puzzle.Include
