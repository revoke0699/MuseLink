import { useState } from "react";
import { Check, Copy } from "lucide-react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { ConfirmAction, type Confirmation } from "@/components/feedback";
import { useLanguage } from "@/lib/i18n";
import { copyText, errorText } from "./api";

export function CopyButton({ text, label }: { text: string; label: string }) {
  const { t } = useLanguage();
  const [copied, setCopied] = useState(false);
  return <Button type="button" variant="outline" size="sm" onClick={async () => {
    if (await copyText(text)) {
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } else toast.error(t("复制失败，请手动选择文本复制。"));
  }}>{copied ? <Check data-icon="inline-start" /> : <Copy data-icon="inline-start" />}{copied ? t("已复制") : label}</Button>;
}

/** 确认弹窗状态：`ask` 打开，`dialog` 放进页面。 */
export function useConfirm() {
  const [value, setValue] = useState<Confirmation | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const ask = (title: string, description: string, action: string, run: () => Promise<unknown>) => {
    setError(null);
    setValue({
      title, description, action,
      execute: async () => {
        setBusy(true);
        try { await run(); return true; } catch (e) { setError(errorText(e)); return false; } finally { setBusy(false); }
      },
    });
  };
  const dialog = <ConfirmAction value={value} close={() => setValue(null)} busy={busy} error={error} restoreFocus={() => {}} />;
  return { ask, dialog };
}

export function formatWhen(iso: string | null, language: string) {
  if (!iso) return "";
  const date = new Date(iso);
  return Number.isNaN(date.getTime()) ? iso : new Intl.DateTimeFormat(language, { dateStyle: "short", timeStyle: "medium" }).format(date);
}
