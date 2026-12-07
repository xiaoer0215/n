import { t, useLocale } from "../lib/i18n";
import { useEffect, useState } from "react";
import * as Popover from "@radix-ui/react-popover";
import { Command } from "cmdk";
import { ChevronDown, Download, Loader2, Search, Cpu } from "lucide-react";
import type { FetchedModel } from "../types";
import { Button } from "./ui/button";
import { Input } from "./ui/input";
import { cn } from "../lib/utils";
import ModelCompatibility from "./ModelCompatibility";

export interface ModelInputProps {
  value: string;
  onChange: (value: string) => void;
  models: FetchedModel[];
  placeholder: string;
  id: string;
  onRefresh: () => void;
  refreshing: boolean;
  refreshDisabled?: boolean;
  accentColor?: "blue" | "purple" | "emerald" | "orange";
  label?: string;
  hideCompatibility?: boolean;
}

export function ModelInput({
  value,
  onChange,
  models,
  placeholder,
  id,
  onRefresh,
  refreshing,
  refreshDisabled = false,
  accentColor = "blue",
  label,
  hideCompatibility = false,
}: ModelInputProps) {
  useLocale();
  const [open, setOpen] = useState(false);
  useEffect(() => {
    setOpen(models.length > 0);
  }, [models]);
  const grouped = new Map<string, FetchedModel[]>();
  for (const model of models) {
    const vendor = model.ownedBy || "Other";
    const group = grouped.get(vendor) || [];
    group.push(model);
    grouped.set(vendor, group);
  }

  const isBlue = accentColor === "blue";
  const isEmerald = accentColor === "emerald";
  const isOrange = accentColor === "orange";

  return (
    <div className="space-y-2">
      <div className="flex items-center justify-between gap-2">
        <label
          htmlFor={id}
          className="text-xs font-semibold text-slate-700 dark:text-gray-300 flex items-center gap-1.5"
        >
          <Cpu
            size={14}
            className={
              isBlue
                ? "text-blue-500 dark:text-blue-400"
                : isEmerald
                  ? "text-emerald-500 dark:text-emerald-400"
                  : isOrange
                    ? "text-orange-500 dark:text-orange-400"
                    : "text-purple-500 dark:text-purple-400"
            }
          />
          {label ?? t("ui.c713f2569cd3")}
        </label>
        <Button
          type="button"
          variant="outline"
          size="sm"
          onClick={onRefresh}
          disabled={refreshing || refreshDisabled}
          className={cn(
            "h-7 shrink-0 gap-1.5 text-xs rounded-lg transition-all",
            "border-slate-200 bg-white hover:bg-slate-50 text-slate-700",
            "dark:border-white/10 dark:bg-[#141724]/60 dark:hover:bg-[#1c2033] dark:text-gray-300",
            refreshing && "opacity-75 cursor-not-allowed",
          )}
        >
          {refreshing ? (
            <Loader2 size={13} className="animate-spin text-blue-500" />
          ) : (
            <Download
              size={13}
              className="text-slate-500 dark:text-gray-400 group-hover:text-slate-800 dark:group-hover:text-white"
            />
          )}
          {t("ui.941d9a6e3599")}
        </Button>
      </div>

      <Popover.Root open={open && models.length > 0} onOpenChange={setOpen}>
        <Popover.Anchor asChild>
          <div className="relative min-w-0">
            <Input
              id={id}
              value={value}
              onChange={(event) => onChange(event.target.value)}
              placeholder={
                models.length > 0 ? t("toolDirectory.chooseModel") : placeholder
              }
              role="combobox"
              aria-expanded={open && models.length > 0}
              aria-controls={id + "-options"}
              aria-autocomplete="list"
              onClick={() => {
                if (models.length) setOpen(true);
              }}
              onKeyDown={(event) => {
                if (event.key === "ArrowDown" && models.length) {
                  event.preventDefault();
                  setOpen(true);
                }
              }}
              autoComplete="off"
              className={cn(
                "w-full min-w-0 font-mono text-xs rounded-md h-10 tracking-wide pr-10",
                "bg-slate-50/80 dark:bg-[#141724]/80 border-slate-200 dark:border-white/10 text-slate-900 dark:text-gray-200",
                isBlue
                  ? "focus:bg-white dark:focus:bg-[#141724] focus:border-blue-500 focus:ring-1 focus:ring-blue-500/30"
                  : isEmerald
                    ? "focus:bg-white dark:focus:bg-[#141724] focus:border-emerald-500 focus:ring-1 focus:ring-emerald-500/30"
                    : isOrange
                      ? "focus:bg-white dark:focus:bg-[#141724] focus:border-orange-500 focus:ring-1 focus:ring-orange-500/30"
                      : "focus:bg-white dark:focus:bg-[#141724] focus:border-purple-500 focus:ring-1 focus:ring-purple-500/30",
              )}
            />
            {models.length > 0 && (
              <Popover.Trigger asChild>
                <Button
                  type="button"
                  variant="outline"
                  aria-label={t("ui.4e769dd289db")}
                  title={t("ui.4e769dd289db")}
                  className="absolute right-1 top-1 h-8 w-8 border-0 bg-transparent px-0 text-slate-500 shadow-none dark:bg-transparent"
                >
                  <ChevronDown size={15} />
                </Button>
              </Popover.Trigger>
            )}
          </div>
        </Popover.Anchor>
        {models.length > 0 && (
          <Popover.Portal>
            <Popover.Content
              align="start"
                side="bottom"
                avoidCollisions={false}
              sideOffset={6}
              collisionPadding={10}
              className="z-[200] w-[var(--radix-popover-trigger-width)] max-w-[calc(100vw-20px)] overflow-hidden rounded-md border border-slate-200 dark:border-white/10 bg-white dark:bg-[#121522] text-slate-800 dark:text-gray-200 shadow-2xl"
            >
              <Command label={t("ui.df5586278501")}>
                <div className="flex items-center gap-2 border-b border-slate-200 dark:border-white/10 px-3 py-1 bg-slate-50 dark:bg-transparent">
                  <Search
                    size={14}
                    className="shrink-0 text-slate-400 dark:text-gray-400"
                  />
                  <Command.Input
                    placeholder={t("ui.fa3361943354")}
                    className="h-9 min-w-0 flex-1 bg-transparent text-xs outline-none placeholder:text-slate-400 dark:placeholder:text-gray-500 font-mono text-slate-800 dark:text-gray-200"
                  />
                </div>
                <Command.List
                  id={id + "-options"}
                  className="max-h-[min(15rem,calc(var(--radix-popover-content-available-height)-3rem))] overflow-y-auto overscroll-contain p-1.5"
                >
                  <Command.Empty className="py-6 text-center text-xs text-slate-500 dark:text-gray-500">
                    {t("ui.ae7e96bb8888")}
                  </Command.Empty>
                  {[...grouped.keys()].sort().map((vendor) => (
                    <Command.Group
                      key={vendor}
                      heading={vendor}
                      className="[&_[cmdk-group-heading]]:break-words [&_[cmdk-group-heading]]:px-2 [&_[cmdk-group-heading]]:py-1.5 [&_[cmdk-group-heading]]:text-[10px] [&_[cmdk-group-heading]]:uppercase [&_[cmdk-group-heading]]:tracking-wider [&_[cmdk-group-heading]]:text-slate-400 dark:[&_[cmdk-group-heading]]:text-gray-500"
                    >
                      {grouped.get(vendor)!.map((m, index) => (
                        <Command.Item
                          key={`${m.id}-${index}`}
                          value={m.id}
                          keywords={[vendor]}
                          onSelect={() => {
                            onChange(m.id);
                            setOpen(false);
                          }}
                          className={cn(
                            "cursor-pointer break-all rounded-lg px-2.5 py-1.5 text-xs font-mono text-slate-700 dark:text-gray-300 hover:text-slate-950 dark:hover:text-white hover:bg-slate-100 dark:hover:bg-white/10 transition-colors",
                            isBlue
                              ? "data-[selected=true]:bg-blue-50 data-[selected=true]:text-blue-600 dark:data-[selected=true]:bg-blue-500/20 dark:data-[selected=true]:text-blue-300"
                              : isEmerald
                                ? "data-[selected=true]:bg-emerald-50 data-[selected=true]:text-emerald-600 dark:data-[selected=true]:bg-emerald-500/20 dark:data-[selected=true]:text-emerald-300"
                                : isOrange
                                  ? "data-[selected=true]:bg-orange-50 data-[selected=true]:text-orange-600 dark:data-[selected=true]:bg-orange-500/20 dark:data-[selected=true]:text-orange-300"
                                  : "data-[selected=true]:bg-purple-50 data-[selected=true]:text-purple-600 dark:data-[selected=true]:bg-purple-500/20 dark:data-[selected=true]:text-purple-300",
                          )}
                        >
                          {m.id}
                        </Command.Item>
                      ))}
                    </Command.Group>
                  ))}
                </Command.List>
              </Command>
            </Popover.Content>
          </Popover.Portal>
        )}
      </Popover.Root>
      {!hideCompatibility && !id.startsWith("playground") && (
        <ModelCompatibility
          model={value}
          agent={
            isBlue
              ? "codex"
              : isEmerald
                ? "workbuddy"
                : isOrange
                  ? "acciowork"
                  : "claude"
          }
        />
      )}
    </div>
  );
}

export default ModelInput;
