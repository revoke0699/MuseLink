import { useState, type FormEvent } from "react";
import { KeyRound, Pencil, Plus, RefreshCw, Trash2 } from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty";
import { Field, FieldDescription, FieldGroup, FieldLabel, FieldLegend, FieldSet } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { Notice } from "@/components/feedback";
import { useLanguage } from "@/lib/i18n";
import { api, errorText, usePoll, type Host, type Scopes, type Token, type TokenDraft } from "./api";
import { CopyButton, formatWhen, useConfirm } from "./shared";

const scopeLabels = [["search", "搜索"], ["read", "读取"], ["write", "写入"], ["exec", "执行命令"]] as const;
const blank: TokenDraft = { note: "", scopes: { search: true, read: true, write: false, exec: false }, hosts: null, enabled: true };

export default function Tokens({ changed }: { changed: () => Promise<void> }) {
  const { t, language } = useLanguage();
  const tokens = usePoll<{ tokens: Token[] }>("/tokens", 15000);
  const hosts = usePoll<{ hosts: Host[] }>("/hosts", 30000);
  const [editing, setEditing] = useState<{ id: string | null; draft: TokenDraft } | null>(null);
  const [secret, setSecret] = useState<string | null>(null);
  const confirm = useConfirm();
  const reload = async () => { await Promise.all([tokens.reload(), changed()]); };
  const hostName = (id: string) => hosts.data?.hosts.find(host => host.id === id)?.name ?? id;
  const list = tokens.data?.tokens ?? [];
  return <div className="page-stack">
    {tokens.error ? <Notice title={t("操作未完成")} error>{tokens.error}</Notice> : null}
    <Card>
      <CardHeader>
        <CardTitle>{t("令牌")}</CardTitle>
        <CardDescription>{t("每个 Muse 使用一个独立令牌，可以限定它能用的主机和操作。")}</CardDescription>
        <CardAction><Button size="sm" onClick={() => setEditing({ id: null, draft: blank })}><Plus data-icon="inline-start" />{t("新建令牌")}</Button></CardAction>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        {tokens.data && list.length === 0 ? <Empty>
          <EmptyHeader><EmptyMedia variant="icon"><KeyRound /></EmptyMedia><EmptyTitle>{t("还没有令牌")}</EmptyTitle><EmptyDescription>{t("新建一个令牌并交给 Muse，它才能调用网关。")}</EmptyDescription></EmptyHeader>
        </Empty> : null}
        {list.map(token => <div key={token.id} className="flex flex-col gap-3 rounded-lg border p-4">
          <div className="flex flex-wrap items-start justify-between gap-3">
            <div className="flex min-w-0 flex-col gap-1">
              <div className="flex flex-wrap items-center gap-2">
                <span className="font-medium">{token.note || token.muse_name || token.id}</span>
                {token.enabled ? null : <Badge variant="secondary">{t("已停用")}</Badge>}
                {scopeLabels.filter(([key]) => token.scopes[key]).map(([key, label]) => <Badge key={key} variant={key === "exec" ? "warning" : "outline"}>{t(label)}</Badge>)}
              </div>
              <span className="font-mono text-xs text-muted-foreground">{token.token_hint}</span>
            </div>
            <div className="flex flex-wrap gap-2">
              <Button size="sm" variant="outline" onClick={() => setEditing({ id: token.id, draft: { note: token.note, scopes: token.scopes, hosts: token.hosts, enabled: token.enabled } })}><Pencil data-icon="inline-start" />{t("编辑")}</Button>
              <Button size="sm" variant="outline" onClick={() => confirm.ask(
                t("轮换这个令牌？"),
                t("旧令牌立即失效，需要把新令牌重新交给 Muse。"),
                t("轮换令牌"),
                async () => { const result = await api<{ secret: string }>("POST", `/tokens/${token.id}/rotate`); setSecret(result.secret); await reload(); },
              )}><RefreshCw data-icon="inline-start" />{t("轮换")}</Button>
              <Button size="sm" variant="outline" aria-label={t("删除令牌 {0}", token.note || token.id)} onClick={() => confirm.ask(
                t("删除这个令牌？"),
                t("使用它的 Muse 会立即失去访问权限。"),
                t("删除令牌"),
                async () => { await api("DELETE", `/tokens/${token.id}`); toast.success(t("令牌已删除")); await reload(); },
              )}><Trash2 /></Button>
            </div>
          </div>
          <dl className="detail-grid">
            <div><dt className="text-muted-foreground">{t("可用主机")}</dt><dd>{token.hosts === null ? t("全部主机") : token.hosts.length ? token.hosts.map(hostName).join("、") : t("无")}</dd></div>
            <div><dt className="text-muted-foreground">{t("最近使用")}</dt><dd>{token.last_used_at ? formatWhen(token.last_used_at, language) : t("从未使用")}</dd></div>
          </dl>
        </div>)}
      </CardContent>
    </Card>
    {editing ? <TokenDialog id={editing.id} initial={editing.draft} hosts={hosts.data?.hosts ?? []} close={() => setEditing(null)} saved={async created => { if (created) setSecret(created); await reload(); }} /> : null}
    <Dialog open={secret !== null} onOpenChange={open => { if (!open) setSecret(null); }}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>{t("请立即保存令牌")}</DialogTitle>
          <DialogDescription>{t("令牌只显示这一次，关闭后无法再次查看。")}</DialogDescription>
        </DialogHeader>
        <code className="block rounded-md border bg-muted/40 p-3 font-mono text-xs break-all select-all">{secret}</code>
        <DialogFooter>
          {secret ? <CopyButton text={secret} label={t("复制令牌")} /> : null}
          <Button onClick={() => setSecret(null)}>{t("我已保存")}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
    {confirm.dialog}
  </div>;
}

function TokenDialog({ id, initial, hosts, close, saved }: { id: string | null; initial: TokenDraft; hosts: Host[]; close: () => void; saved: (secret: string | null) => Promise<void> }) {
  const { t } = useLanguage();
  const [draft, setDraft] = useState(initial);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const setScope = (key: keyof Scopes, value: boolean) => setDraft(current => ({ ...current, scopes: { ...current.scopes, [key]: value } }));
  const limited = draft.hosts !== null;
  const toggleHost = (hostId: string, on: boolean) => setDraft(current => {
    const next = new Set(current.hosts ?? []);
    if (on) next.add(hostId); else next.delete(hostId);
    return { ...current, hosts: [...next] };
  });
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setBusy(true);
    setError(null);
    try {
      const result = await api<{ secret?: string }>(id ? "PUT" : "POST", id ? `/tokens/${id}` : "/tokens", draft);
      toast.success(t("令牌已保存"));
      await saved(result.secret ?? null);
      close();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };
  return <Dialog open onOpenChange={open => { if (!open && !busy) close(); }}>
    <DialogContent className="max-h-[90dvh] overflow-y-auto">
      <DialogHeader>
        <DialogTitle>{id ? t("编辑令牌") : t("新建令牌")}</DialogTitle>
        <DialogDescription>{t("权限只在这里设定的范围内生效。")}</DialogDescription>
      </DialogHeader>
      <form onSubmit={event => void submit(event)}>
        <FieldGroup>
          <Field>
            <FieldLabel htmlFor="token-note">{t("备注")}</FieldLabel>
            <Input id="token-note" value={draft.note} onChange={event => setDraft(current => ({ ...current, note: event.target.value }))} maxLength={64} placeholder={t("例如：运维 Muse")} />
          </Field>
          <FieldSet>
            <FieldLegend variant="label">{t("允许的操作")}</FieldLegend>
            {scopeLabels.map(([key, label]) => <Field key={key} orientation="horizontal">
              <Switch id={`scope-${key}`} checked={draft.scopes[key]} onCheckedChange={value => setScope(key, value)} />
              <FieldLabel htmlFor={`scope-${key}`}>{t(label)}</FieldLabel>
            </Field>)}
            {draft.scopes.exec ? <FieldDescription>{t("执行命令还需要主机本身开启「允许执行命令」。")}</FieldDescription> : null}
          </FieldSet>
          <FieldSet>
            <FieldLegend variant="label">{t("可用主机")}</FieldLegend>
            <Field orientation="horizontal">
              <Switch id="token-all-hosts" checked={!limited} onCheckedChange={value => setDraft(current => ({ ...current, hosts: value ? null : [] }))} />
              <FieldLabel htmlFor="token-all-hosts">{t("全部主机")}</FieldLabel>
            </Field>
            {limited ? hosts.map(host => <Field key={host.id} orientation="horizontal">
              <Switch id={`token-host-${host.id}`} checked={draft.hosts?.includes(host.id) ?? false} onCheckedChange={value => toggleHost(host.id, value)} />
              <FieldLabel htmlFor={`token-host-${host.id}`}>{host.name}</FieldLabel>
            </Field>) : <FieldDescription>{t("包括以后添加的主机。")}</FieldDescription>}
          </FieldSet>
          <Field orientation="horizontal">
            <Switch id="token-enabled" checked={draft.enabled} onCheckedChange={value => setDraft(current => ({ ...current, enabled: value }))} />
            <FieldLabel htmlFor="token-enabled">{t("启用这个令牌")}</FieldLabel>
          </Field>
          {error ? <Notice title={t("操作未完成")} error>{error}</Notice> : null}
        </FieldGroup>
        <DialogFooter className="mt-4">
          <Button type="button" variant="outline" disabled={busy} onClick={close}>{t("取消")}</Button>
          <Button type="submit" disabled={busy}>{busy ? t("正在处理…") : t("保存")}</Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>;
}
