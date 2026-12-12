module
prelude
public import Expected
import Anneal.MirWp
namespace Proof
open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp

theorem correct : Spec.gate Captured.program := by
  intro primary requested
  have checked : execProg (entryProgForBody Captured.program 0) 10
      (Spec.call primary requested)
      (fun out => out = Spec.expected primary requested) := by
    cases primary <;> cases requested <;> rfl
  have ⟨post, terminates, out, returned, result⟩ :=
    wellFormed_and_spec_of_wp (entryProgForBody Captured.program 0)
      (Spec.call primary requested) 10 (fun out => out = Spec.expected primary requested)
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
      change checkArgsMatch args [.bool, .bool] = true at valid
      let ⟨a, rest, ha, va, tail⟩ := checkArgsMatch_cons_iff.mp valid
      let ⟨b, last, hb, vb, empty⟩ := checkArgsMatch_cons_iff.mp tail
      let ⟨x, hx⟩ := checkVal_bool_iff.mp va
      let ⟨y, hy⟩ := checkVal_bool_iff.mp vb
      have h := checkArgsMatch_nil_iff.mp empty
      subst ha hb hx hy h
      exact (correct x y).1.1
  | succ id => cases found
end Proof
