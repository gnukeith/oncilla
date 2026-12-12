module
prelude
public import Expected
import Anneal.MirWp
namespace Proof
open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp

theorem correct : Spec.gate Captured.program := by
  intro primary approved isLocal manual
  have checked : execProg (entryProgForBody Captured.program 0) 30
      (Spec.call primary approved isLocal manual)
      (fun out => out = Spec.expected primary approved isLocal manual) := by
    cases primary <;> cases approved <;> cases isLocal <;> cases manual <;> rfl
  have ⟨post, terminates, out, returned, result⟩ :=
    wellFormed_and_spec_of_wp (entryProgForBody Captured.program 0)
      (Spec.call primary approved isLocal manual) 30 (fun out => out = Spec.expected primary approved isLocal manual)
      (wpProg_of_execProg checked)
  exact ⟨post, terminates, result ▸ returned⟩

public theorem verify : Expected.claim := by
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_, correct⟩
  intro id body found
  cases id with
  | zero =>
      have same : Captured.program.bodies[0] = body := Option.some.inj found
      subst body
      refine ⟨found, rfl, ?_⟩
      intro args valid _
      change checkArgsMatch args [.bool, .bool, .bool, .bool] = true at valid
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
      exact (correct x y z w).1.1
  | succ id => cases found
end Proof
