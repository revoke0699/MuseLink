import { useState, type FormEvent } from "react";
import { Pencil, Plug, Plus, Server, Trash2 } from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Dialog, DialogContent, DialogDescription, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty";
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Switch } from "@/components/ui/switch";
import { Notice } from "@/components/feedback";
import { useLanguage } from "@/lib/i18n";
import { api, errorText, usePoll, type Host, type HostDraft, type HostTest, type Overview, type Probe } from "./api";
import { CopyButton, useConfirm } from "./shared";

const blank: HostDraft = { id: "", name: "", address: "", port: 22, user: "", key_path: null, host_key: "", roots: [], enabled: true, read_only: false, exec_enabled: false };

export default function Hosts({ overview, changed }: { overview: Overview | null; changed: () => Promise<void> }) {
  const { t } = useLanguage();
  const hosts = usePoll<{ hosts: Host[] }>("/hosts", 15000);
  const [editing, setEditing] = useState<{ draft: HostDraft; existing: boolean } | null>(null);
  const [tests, setTests] = useState<Record<string, HostTest | "running">>({});
  const confirm = useConfirm();
  const reload = async () => { await Promise.all([hosts.reload(), changed()]); };
  const test = async (id: string) => {
    setTests(current => ({ ...current, [id]: "running" }));
    try {
      const result = await api<HostTest>("POST", `/hosts/${id}/test`);
      setTests(current => ({ ...current, [id]: result }));
    } catch (e) {
      setTests(current => ({ ...current, [id]: { ok: false, error: errorText(e) } }));
    }
  };
  const list = hosts.data?.hosts ?? [];
  return <div className="page-stack">
    {hosts.error ? <Notice title={t("操作未完成")} error>{hosts.error}</Notice> : null}
    <Card>
      <CardHeader>
        <CardTitle>{t("网关公钥")}</CardTitle>
        <CardDescription>{t("把这行公钥加到每台服务器上专用账户的 authorized_keys 里，网关就能用它登录。")}</CardDescription>
        {overview ? <CardAction><CopyButton text={overview.public_key} label={t("复制公钥")} /></CardAction> : null}
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        <code className="block rounded-md border bg-muted/40 p-3 font-mono text-xs break-all">{overview?.public_key ?? "…"}</code>
        <Notice title={t("建议使用专用的受限账户")} tone="warning">{t("命令以该 SSH 账户的权限执行，允许目录只约束文件读写。不要使用 root。")}</Notice>
      </CardContent>
    </Card>
    <Card>
      <CardHeader>
        <CardTitle>{t("主机")}</CardTitle>
        <CardDescription>{t("网关通过 SSH 连接这些内网服务器。")}</CardDescription>
        <CardAction><Button size="sm" onClick={() => setEditing({ draft: blank, existing: false })}><Plus data-icon="inline-start" />{t("添加主机")}</Button></CardAction>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        {hosts.data && list.length === 0 ? <Empty>
          <EmptyHeader><EmptyMedia variant="icon"><Server /></EmptyMedia><EmptyTitle>{t("还没有主机")}</EmptyTitle><EmptyDescription>{t("添加第一台服务器后，Muse 才能通过网关访问它。")}</EmptyDescription></EmptyHeader>
        </Empty> : null}
        {list.map(host => {
          const result = tests[host.id];
          return <div key={host.id} className="flex flex-col gap-3 rounded-lg border p-4">
            <div className="flex flex-wrap items-start justify-between gap-3">
              <div className="flex min-w-0 flex-col gap-1">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="font-medium">{host.name}</span>
                  <Badge variant="outline" className="font-mono">{host.id}</Badge>
                  {host.enabled ? null : <Badge variant="secondary">{t("已停用")}</Badge>}
                  {host.read_only ? <Badge variant="secondary">{t("文件只读")}</Badge> : null}
                  {host.exec_enabled ? <Badge variant="warning">{t("允许执行命令")}</Badge> : null}
                </div>
                <span className="font-mono text-xs text-muted-foreground break-all">{host.user}@{host.address}:{host.port}</span>
              </div>
              <div className="flex flex-wrap gap-2">
                <Button size="sm" variant="outline" disabled={result === "running"} onClick={() => void test(host.id)}><Plug data-icon="inline-start" />{result === "running" ? t("正在测试…") : t("测试连接")}</Button>
                <Button size="sm" variant="outline" onClick={() => setEditing({ draft: { ...host }, existing: true })}><Pencil data-icon="inline-start" />{t("编辑")}</Button>
                <Button size="sm" variant="outline" aria-label={t("删除主机 {0}", host.name)} onClick={() => confirm.ask(
                  t("删除主机 {0}？", host.name),
                  t("删除后 Muse 无法再通过网关访问这台服务器，只授权了这台主机的令牌会一并吊销；服务器上的文件不受影响。"),
                  t("删除主机"),
                  async () => { await api("DELETE", `/hosts/${host.id}`); toast.success(t("主机已删除")); await reload(); },
                )}><Trash2 /></Button>
              </div>
            </div>
            <dl className="detail-grid">
              <div><dt className="text-muted-foreground">{t("允许目录")}</dt><dd className="font-mono text-xs break-all">{host.roots.length ? host.roots.join("  ") : t("未设置，文件接口不可用")}</dd></div>
              <div><dt className="text-muted-foreground">{t("主机指纹")}</dt><dd className="font-mono text-xs break-all">{host.fingerprint}</dd></div>
            </dl>
            {result && result !== "running" ? <Notice title={result.ok ? t("连接正常") : t("连接失败")} error={!result.ok}>
              {result.identity ? <p className="font-mono text-xs">{result.identity}</p> : null}
              {result.error ? <p>{result.error}</p> : null}
              {result.roots?.filter(root => !root.ok).map(root => <p key={root.path}>{t("目录不存在或无权访问：{0}", root.path)}</p>)}
            </Notice> : null}
          </div>;
        })}
      </CardContent>
    </Card>
    {editing ? <HostDialog initial={editing.draft} existing={editing.existing} close={() => setEditing(null)} saved={reload} /> : null}
    {confirm.dialog}
  </div>;
}

function HostDialog({ initial, existing, close, saved }: { initial: HostDraft; existing: boolean; close: () => void; saved: () => Promise<void> }) {
  const { t } = useLanguage();
  const [draft, setDraft] = useState(initial);
  const [roots, setRoots] = useState(initial.roots.join("\n"));
  const [probe, setProbe] = useState<Probe | null>(null);
  const [busy, setBusy] = useState<"probe" | "save" | null>(null);
  const [error, setError] = useState<string | null>(null);
  const set = <K extends keyof HostDraft>(key: K, value: HostDraft[K]) => setDraft(current => ({ ...current, [key]: value }));
  const endpointChanged = draft.address !== initial.address || draft.port !== initial.port;
  const fetchKey = async () => {
    setBusy("probe");
    setError(null);
    try {
      const result = await api<Probe>("POST", "/hosts/probe", { address: draft.address.trim(), port: draft.port });
      setProbe(result);
      set("host_key", result.host_key);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(null);
    }
  };
  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setBusy("save");
    setError(null);
    const body: HostDraft = {
      id: draft.id, name: draft.name, address: draft.address, port: draft.port, user: draft.user,
      key_path: draft.key_path?.trim() || null, host_key: draft.host_key,
      roots: roots.split("\n").map(line => line.trim()).filter(Boolean),
      enabled: draft.enabled, read_only: draft.read_only, exec_enabled: draft.exec_enabled,
    };
    try {
      await api(existing ? "PUT" : "POST", existing ? `/hosts/${initial.id}` : "/hosts", body);
      toast.success(t("主机已保存"));
      await saved();
      close();
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(null);
    }
  };
  return <Dialog open onOpenChange={open => { if (!open && !busy) close(); }}>
    <DialogContent className="max-h-[90dvh] overflow-y-auto sm:max-w-xl">
      <DialogHeader>
        <DialogTitle>{existing ? t("编辑主机") : t("添加主机")}</DialogTitle>
        <DialogDescription>{t("网关只连接指纹一致的服务器。")}</DialogDescription>
      </DialogHeader>
      <form onSubmit={event => void submit(event)}>
        <FieldGroup>
          <Field>
            <FieldLabel htmlFor="host-name">{t("名称")}</FieldLabel>
            <Input id="host-name" value={draft.name} onChange={event => set("name", event.target.value)} maxLength={64} required />
          </Field>
          <div className="grid grid-cols-[minmax(0,1fr)_6rem] gap-3">
            <Field>
              <FieldLabel htmlFor="host-address">{t("地址")}</FieldLabel>
              <Input id="host-address" value={draft.address} onChange={event => set("address", event.target.value)} placeholder="10.0.0.12" required />
            </Field>
            <Field>
              <FieldLabel htmlFor="host-port">{t("SSH 端口")}</FieldLabel>
              <Input id="host-port" type="number" min={1} max={65535} value={draft.port} onChange={event => set("port", Number(event.target.value) || 22)} required />
            </Field>
          </div>
          <Field>
            <FieldLabel htmlFor="host-user">{t("SSH 用户")}</FieldLabel>
            <Input id="host-user" value={draft.user} onChange={event => set("user", event.target.value)} placeholder="muselink" autoComplete="off" required />
          </Field>
          <Field>
            <FieldLabel htmlFor="host-key">{t("主机公钥")}</FieldLabel>
            <div className="flex gap-2">
              <Input id="host-key" className="font-mono text-xs" value={draft.host_key} onChange={event => { set("host_key", event.target.value); setProbe(null); }} placeholder="ssh-ed25519 AAAA…" required />
              <Button type="button" variant="outline" disabled={!draft.address.trim() || busy !== null} onClick={() => void fetchKey()}>{busy === "probe" ? t("正在获取…") : t("获取")}</Button>
            </div>
            <FieldDescription>{t("可以点「获取」从服务器读取，也可以粘贴服务器 /etc/ssh 下的 .pub 内容。")}</FieldDescription>
          </Field>
          {probe ? <Notice title={t("请核对指纹")} tone="warning">
            <p className="font-mono text-xs break-all">{probe.fingerprint}</p>
            <p>{t("在服务器上运行 ssh-keygen -lf /etc/ssh/ssh_host_ed25519_key.pub 对比，一致后再保存。")}</p>
          </Notice> : null}
          {existing && endpointChanged && !probe ? <Notice title={t("地址已变更")} tone="warning">{t("如果换了服务器，请重新获取并核对主机公钥。")}</Notice> : null}
          <Field>
            <FieldLabel htmlFor="host-roots">{t("允许目录")}</FieldLabel>
            <textarea id="host-roots" className="min-h-20 rounded-md border bg-transparent px-3 py-2 font-mono text-xs outline-none focus-visible:ring-2 focus-visible:ring-ring" value={roots} onChange={event => setRoots(event.target.value)} placeholder={"/srv/app\n/var/log"} />
            <FieldDescription>{t("每行一个绝对路径。文件读写只能在这些目录内进行。")}</FieldDescription>
          </Field>
          <Field>
            <FieldLabel htmlFor="host-keypath">{t("私钥文件")}</FieldLabel>
            <Input id="host-keypath" className="font-mono text-xs" value={draft.key_path ?? ""} onChange={event => set("key_path", event.target.value)} placeholder="/keys/id_ed25519" />
            <FieldDescription>{t("留空使用网关公钥对应的私钥。填写时为容器内的绝对路径，且私钥不能带口令。")}</FieldDescription>
          </Field>
          <Field orientation="horizontal">
            <Switch id="host-enabled" checked={draft.enabled} onCheckedChange={value => set("enabled", value)} />
            <FieldLabel htmlFor="host-enabled">{t("启用这台主机")}</FieldLabel>
          </Field>
          <Field orientation="horizontal">
            <Switch id="host-readonly" checked={draft.read_only} onCheckedChange={value => set("read_only", value)} />
            <FieldLabel htmlFor="host-readonly">{t("文件只读")}</FieldLabel>
          </Field>
          <Field orientation="horizontal">
            <Switch id="host-exec" checked={draft.exec_enabled} onCheckedChange={value => set("exec_enabled", value)} />
            <FieldLabel htmlFor="host-exec">{t("允许执行命令")}</FieldLabel>
          </Field>
          {draft.exec_enabled ? <Notice title={t("命令不受允许目录限制")} tone="warning">{t("只读命令直接执行，其余命令需要你在「审批」页批准。命令能做什么取决于 SSH 账户的权限。")}</Notice> : null}
          {error ? <Notice title={t("操作未完成")} error>{error}</Notice> : null}
        </FieldGroup>
        <DialogFooter className="mt-4">
          <Button type="button" variant="outline" disabled={busy !== null} onClick={close}>{t("取消")}</Button>
          <Button type="submit" disabled={busy !== null}>{busy === "save" ? t("正在处理…") : t("保存")}</Button>
        </DialogFooter>
      </form>
    </DialogContent>
  </Dialog>;
}
