import type { Suggestion } from "./sdk.ts";

export default [
  { label: "Compare ideas", prompt: "Help me compare the strengths and weaknesses of these ideas: " },
  { label: "Plan my day", prompt: "Help me plan my day. Ask about my priorities and deadlines first." },
  { label: "Draft a message", prompt: "Help me draft a message. Ask who it’s for and what I want to say." },
] satisfies readonly Suggestion[];
