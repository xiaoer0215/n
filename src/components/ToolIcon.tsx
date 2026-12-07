import { Blocks } from "lucide-react";
import { resolveToolIcon } from "../lib/tool-icons";
import { OpenAIIcon } from "./BrandIcons";

export function ToolHeadingIcon({ id }: { id: string }) {
  return <span aria-hidden="true" className="inline-flex h-9 w-9 shrink-0 items-center justify-center text-slate-900 dark:text-white"><ToolIcon id={id} size={36} /></span>;
}

export function ToolIcon({ id, size = 20 }: { id: string; size?: number }) {
  const icon = resolveToolIcon(id);
  if (id === "codex") return <OpenAIIcon size={size} />;
  if (!icon) return <Blocks aria-hidden="true" size={size} />;
  return (
    <img
      alt=""
      src={icon.src}
      width={size}
      height={size}
      style={{ width: size, height: size }}
      draggable={false}
      className={`shrink-0 object-contain ${icon.monochrome ? "dark:invert" : ""} ${id === "kimi_code" ? "rounded-sm dark:bg-white dark:p-px" : ""}`}
    />
  );
}
