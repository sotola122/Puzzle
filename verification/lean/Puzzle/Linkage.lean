import Puzzle.Generated.PuzzleFmt
import Puzzle.Counters
import Puzzle.Headings

/-!
# The Rust section-number arithmetic computes the model

`Puzzle.Generated.PuzzleFmt` is the translation of `puzzle_fmt::numbering` by
Charon and Aeneas (`extract.sh`). The theorems here show that it computes
`Headings.action` and `Counters.step`, the functions that `Headings.rewrite`
and the theorems about section numbers are stated with.
-/

open Aeneas Aeneas.Std Result

-- The case splits below run one tactic script on every branch.
set_option linter.unusedTactic false
set_option linter.unnecessarySeqFocus false

namespace Puzzle.Linkage

open puzzle_fmt

/-- The counters of the Rust code as natural numbers. -/
def nats (c : Array U32 5#usize) : List Nat := c.val.map (·.val)

/-- `NumberMode` in the model. -/
def mode : NumberMode → Headings.Mode
  | .Keep => .keep
  | .Add => .add
  | .Update => .update
  | .Remove => .remove

/-- `numbering::Action` in the model. -/
def act : numbering.Action → Headings.Action
  | .Keep => .keep
  | .Strip => .strip
  | .Number => .number

/-- `u8::clamp(x, 1, 5)`: Aeneas models it without a specification. -/
theorem clamp_spec (x : U8) :
    core.cmp.impls.OrdU8.clamp x 1#u8 5#u8 ⦃ r =>
      r.val = if x.val < 1 then 1 else if 5 < x.val then 5 else x.val ⦄ := by
  simp only [core.cmp.impls.OrdU8.clamp, UScalar.clamp]
  step*
  all_goals (split_ifs <;> scalar_tac)

/-- `numbering::action` never panics and computes `Headings.action`. -/
theorem action_spec (m : NumberMode) (depth : U8) (level : Usize) :
    numbering.action m depth level ⦃ a =>
      act a = Headings.action (mode m) depth.val level.val ⦄ := by
  unfold numbering.action
  step with clamp_spec as ⟨d, hd⟩
  have hfrom : (core.convert.num.FromUsizeU8.from d).val = d.val :=
    core.convert.num.FromUsizeU8.from_val_eq d
  simp only [lift]
  step* <;> simp only [act, mode, Headings.action] <;> split_ifs at hd ⊢ <;>
    first | rfl | (exfalso; scalar_tac)

@[simp] theorem length_nats (c : Array U32 5#usize) : (nats c).length = 5 := by
  simp [nats]

theorem nats_set (c : Array U32 5#usize) (i : Usize) (x : U32) :
    nats (c.set i x) = (nats c).set i.val x.val := by
  simp [nats, List.map_set]

/-- The loop of `advance` sets the counters from `j` on to 0. -/
theorem advance_loop_spec (c : Array U32 5#usize) (j : Usize) (hj : j.val ≤ 5) :
    numbering.advance_loop c j ⦃ c' =>
      nats c' = (nats c).mapIdx fun k x => if k < j.val then x else 0 ⦄ := by
  unfold numbering.advance_loop
  apply loop.spec_decr_nat (fun p => 5 - p.2.val)
    (fun p => j.val ≤ p.2.val ∧ p.2.val ≤ 5 ∧
      nats p.1 = (nats c).mapIdx fun k x => if k < j.val ∨ p.2.val ≤ k then x else 0)
  · rintro ⟨c1, j1⟩ ⟨hj1, hj5, hc⟩
    simp only
    unfold numbering.advance_loop.body
    simp only [numbering.LEVELS]
    split
    · step*
      refine ⟨by scalar_tac, by scalar_tac, ?_, by scalar_tac⟩
      rw [a_post, nats_set, hc]
      apply List.ext_getElem (by simp)
      intro k h1 h2
      simp only [List.getElem_set, List.getElem_mapIdx]
      split <;> split <;> (try split) <;> simp_all <;> scalar_tac
    · simp only [WP.spec_ok]
      rw [hc]
      apply List.ext_getElem (by simp)
      intro k h1 h2
      simp only [List.getElem_mapIdx]
      have : j1.val = 5 := by scalar_tac
      simp only [List.length_mapIdx, length_nats] at h1
      split <;> split <;> simp_all <;> omega
  · refine ⟨Nat.le_refl _, hj, ?_⟩
    apply List.ext_getElem (by simp)
    intro k h1 h2
    simp only [List.getElem_mapIdx]
    split <;> simp_all <;> omega

/-- `numbering::advance` computes `Counters.step` on a heading of level 2-6
whose counter is below `u32::MAX`. -/
theorem advance_spec (c : Array U32 5#usize) (level : Usize)
    (hl : Counters.Valid level.val) (hov : (nats c)[level.val - 2]! < U32.max) :
    numbering.advance c level ⦃ c' => nats c' = Counters.step (nats c) level.val ⦄ := by
  simp only [Counters.Valid] at hl
  unfold numbering.advance
  step*
  have key : (nats c)[level.val - 2]! = i1.val := by
    have hlt : i.val < c.val.length := by simp; scalar_tac
    rw [i1_post, ← i_post]
    simp [nats, List.getElem?_eq_getElem hlt]
  step*
  apply WP.spec_mono (advance_loop_spec a j (by scalar_tac))
  intro c' hc'
  have hci : ∀ h : i.val < (nats c).length, (nats c)[i.val] = i1.val := by
    intro h; simp [nats, i1_post]
  rw [hc', a_post, nats_set]
  apply List.ext_getElem (by simp [Counters.step])
  intro k h1 h2
  simp only [List.length_mapIdx, List.length_set, length_nats] at h1
  simp only [Counters.step, List.getElem_mapIdx, List.getElem_set]
  by_cases hk : k = i.val
  · subst hk
    have := hci (by simpa using h1)
    split_ifs <;> omega
  · split_ifs <;> first | rfl | omega

end Puzzle.Linkage
