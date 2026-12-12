module
prelude
public import Trusted.MirSemantics
@[expose] public section
namespace Spec
open Trusted.MirAst Trusted.MirSemantics

def call (primary requested : Bool) : Query :=
  { args := [.bool primary, .bool requested] }

def expected (primary requested : Bool) : TerminalOut :=
  .returned ⟨.bool (if primary then requested else false), ⟨[]⟩⟩

noncomputable def gate (p : Program) : Prop :=
  ∀ primary requested : Bool,
    let entry := entryProgForBody p 0
    let q := call primary requested
    SatisfiesPost entry q (fun out => out = expected primary requested) ∧
      (¬ Diverges entry q) ∧ Behavior entry q (expected primary requested)

noncomputable def specs : Specs := ⟨fun _ _ => True, gate⟩
end Spec
end
