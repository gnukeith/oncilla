module
prelude
public import Expected
import Anneal.MirWp
namespace Proof
open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp

theorem proveRule (id : Nat) (f : Spec.Policy)
    (checked : ∀ a b c d, execProg (entryProgForBody Captured.program id) 30
      (Spec.call a b c d) (fun out => out = Spec.expected (f a b c d))) :
    Spec.rule Captured.program id f := by
  intro a b c d
  have ⟨post, terminates, out, returned, result⟩ :=
    wellFormed_and_spec_of_wp (entryProgForBody Captured.program id)
      (Spec.call a b c d) 30 (fun out => out = Spec.expected (f a b c d))
      (wpProg_of_execProg (checked a b c d))
  exact ⟨post, terminates, result ▸ returned⟩

theorem correct : Spec.gate Captured.program := by
  refine ⟨rfl, proveRule 0 _ ?_, proveRule 1 _ ?_, proveRule 2 _ ?_,
    proveRule 3 _ ?_, proveRule 4 _ ?_, proveRule 5 _ ?_⟩
  all_goals
    intro a b c d
    cases a <;> cases b <;> cases c <;> cases d <;> rfl

theorem validBody {id : Nat} {body : Body} {f : Spec.Policy}
    (found : Trusted.MirSemantics.getElem? Captured.program.bodies id = some body)
    (staticOk : BodyStaticAdmitted Captured.program body = true)
    (signature : (body.locals.drop 1).take body.argumentCount = [.bool, .bool, .bool, .bool])
    (rule : Spec.rule Captured.program id f) :
    BodyVerified Captured.program id body (Spec.specs.safety body.identity) := by
  refine ⟨found, staticOk, ?_⟩
  intro args valid _
  unfold ValidEntryArgs at valid
  rw [signature] at valid
  let ⟨a, rest, ha, va, tail⟩ := checkArgsMatch_cons_iff.mp valid
  let ⟨b, more, hb, vb, tail2⟩ := checkArgsMatch_cons_iff.mp tail
  let ⟨c, rest3, hc, vc, tail3⟩ := checkArgsMatch_cons_iff.mp tail2
  let ⟨d, last, hd, vd, empty⟩ := checkArgsMatch_cons_iff.mp tail3
  let ⟨x, hx⟩ := checkVal_bool_iff.mp va
  let ⟨y, hy⟩ := checkVal_bool_iff.mp vb
  let ⟨z, hz⟩ := checkVal_bool_iff.mp vc
  let ⟨w, hw⟩ := checkVal_bool_iff.mp vd
  have h := checkArgsMatch_nil_iff.mp empty
  subst ha hb hc hd hx hy hz hw h
  exact (rule x y z w).1.1

public theorem verify : Expected.claim := by
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_, correct⟩
  intro id body found
  have ⟨_, h0, h1, h2, h3, h4, h5⟩ := correct
  match id with
  | 0 => cases found; exact validBody rfl rfl rfl h0
  | 1 => cases found; exact validBody rfl rfl rfl h1
  | 2 => cases found; exact validBody rfl rfl rfl h2
  | 3 => cases found; exact validBody rfl rfl rfl h3
  | 4 => cases found; exact validBody rfl rfl rfl h4
  | 5 => cases found; exact validBody rfl rfl rfl h5
  | _ + 6 => cases found
end Proof
