import type { ReactNode } from "react";
import { CheckIcon } from "../../components/icons";

export function NothingHere({ title, text, icon = <CheckIcon size={28} /> }: { title: string; text: string; icon?: ReactNode }) {
  return (
    <div className="cleanup-all-clean">
      <div className="cleanup-all-clean-icon">
        {icon}
      </div>
      <div style={{ fontSize: 16, fontWeight: 700, color: "var(--fg)" }}>{title}</div>
      <div style={{ fontSize: 13, marginTop: 5 }}>{text}</div>
    </div>
  );
}

export function Working({ text }: { text: string }) {
  return (
    <div className="cleanup-all-clean">
      <span className="dv-spinner" />
      <div style={{ fontSize: 13, marginTop: 14 }}>{text}</div>
    </div>
  );
}
