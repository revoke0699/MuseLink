import { useEffect, useMemo, useRef, useState } from "react";
import { Pause, Play, ScrollText } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardAction, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Empty, EmptyDescription, EmptyHeader, EmptyMedia, EmptyTitle } from "@/components/ui/empty";
import { Input } from "@/components/ui/input";
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from "@/components/ui/table";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Notice } from "@/components/feedback";
import { useLanguage } from "@/lib/i18n";
import { api, errorText, type LogEntry } from "./api";
import { formatWhen } from "./shared";

type Kind = "audit" | "runtime";
interface Row { seq: number; raw: string; ts: string; fields: Record<string, unknown> }
const limit = 1000;

function parse(entry: LogEntry): Row {
  try {
    const fields = JSON.parse(entry.text) as Record<string, unknown>;
    return { seq: entry.seq, raw: entry.text, ts: typeof fields.ts === "string" ? fields.ts : "", fields };
  } catch {
    return { seq: entry.seq, raw: entry.text, ts: "", fields: {} };
  }
}

const text = (value: unknown) => typeof value === "string" || typeof value === "number" ? String(value) : "";

export default function Logs({ active }: { active: boolean }) {
  const { t, language } = useLanguage();
  const [kind, setKind] = useState<Kind>("audit");
  const [rows, setRows] = useState<Record<Kind, Row[]>>({ audit: [], runtime: [] });
  const [paused, setPaused] = useState(false);
  const [query, setQuery] = useState("");
  const [error, setError] = useState<string | null>(null);
  const after = useRef<Record<Kind, number | null>>({ audit: null, runtime: null });
  useEffect(() => {
    if (!active || paused) return;
    let disposed = false;
    const load = async () => {
      if (document.hidden) return;
      try {
        const cursor = after.current[kind];
        const batch = await api<{ entries: LogEntry[] }>("GET", `/logs?kind=${kind}&limit=500${cursor === null ? "" : `&after=${cursor}`}`);
        if (disposed) return;
        setError(null);
        if (!batch.entries.length) return;
        after.current[kind] = batch.entries[batch.entries.length - 1].seq;
        setRows(current => {
          const known = new Set(current[kind].map(row => row.seq));
          const merged = [...current[kind], ...batch.entries.filter(entry => !known.has(entry.seq)).map(parse)];
          return { ...current, [kind]: merged.slice(-limit) };
        });
      } catch (e) {
        if (!disposed) setError(errorText(e));
      }
    };
    void load();
    const timer = setInterval(() => void load(), 3000);
    return () => { disposed = true; clearInterval(timer); };
  }, [active, kind, paused]);
  const visible = useMemo(() => {
    const needle = query.trim().toLowerCase();
    const list = needle ? rows[kind].filter(row => row.raw.toLowerCase().includes(needle)) : rows[kind];
    return [...list].reverse();
  }, [kind, query, rows]);
  return <div className="page-stack">
    {error ? <Notice title={t("操作未完成")} error>{error}</Notice> : null}
    <Card>
      <CardHeader>
        <CardTitle>{t("日志")}</CardTitle>
        <CardDescription>{kind === "audit" ? t("Muse 的每次请求：谁、哪台主机、什么路径、结果如何。") : t("服务运行记录：登录、主机和令牌变更、命令的批准与执行。")}</CardDescription>
        <CardAction><Button size="sm" variant="outline" onClick={() => setPaused(value => !value)}>{paused ? <Play data-icon="inline-start" /> : <Pause data-icon="inline-start" />}{paused ? t("继续刷新") : t("暂停刷新")}</Button></CardAction>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        <div className="flex flex-wrap items-center gap-3">
          <Tabs value={kind} onValueChange={value => setKind(value as Kind)}>
            <TabsList><TabsTrigger value="audit">{t("请求审计")}</TabsTrigger><TabsTrigger value="runtime">{t("运行日志")}</TabsTrigger></TabsList>
          </Tabs>
          <Input className="max-w-xs" value={query} onChange={event => setQuery(event.target.value)} placeholder={t("筛选日志")} aria-label={t("筛选日志")} />
        </div>
        {visible.length === 0 ? <Empty>
          <EmptyHeader><EmptyMedia variant="icon"><ScrollText /></EmptyMedia><EmptyTitle>{t("暂无日志")}</EmptyTitle><EmptyDescription>{t("有新的记录时会自动出现。")}</EmptyDescription></EmptyHeader>
        </Empty> : kind === "audit" ? <Table>
          <TableHeader><TableRow><TableHead>{t("时间")}</TableHead><TableHead>{t("令牌")}</TableHead><TableHead>{t("接口")}</TableHead><TableHead>{t("主机")}</TableHead><TableHead>{t("路径")}</TableHead><TableHead>{t("结果")}</TableHead></TableRow></TableHeader>
          <TableBody>{visible.map(row => {
            const code = Number(row.fields.code) || 0;
            return <TableRow key={row.seq} className="log-row">
              <TableCell className="text-xs whitespace-nowrap">{formatWhen(row.ts, language)}</TableCell>
              <TableCell className="text-xs">{text(row.fields.token_name) || text(row.fields.client)}</TableCell>
              <TableCell className="font-mono text-xs">{text(row.fields.method)} {text(row.fields.endpoint).replace("/agent/v1", "")}</TableCell>
              <TableCell className="font-mono text-xs">{text(row.fields.root)}</TableCell>
              <TableCell className="max-w-64 truncate font-mono text-xs" title={text(row.fields.path)}>{text(row.fields.path)}</TableCell>
              <TableCell className="text-xs"><Badge variant={code >= 400 ? "secondary" : "outline"}>{code}</Badge>{row.fields.error ? <span className="ml-2 text-muted-foreground">{text(row.fields.error)}</span> : null}</TableCell>
            </TableRow>;
          })}</TableBody>
        </Table> : <Table>
          <TableHeader><TableRow><TableHead>{t("时间")}</TableHead><TableHead>{t("级别")}</TableHead><TableHead>{t("内容")}</TableHead></TableRow></TableHeader>
          <TableBody>{visible.map(row => <TableRow key={row.seq} className="log-row">
            <TableCell className="text-xs whitespace-nowrap">{formatWhen(row.ts, language)}</TableCell>
            <TableCell><Badge variant={text(row.fields.level) === "info" ? "outline" : "warning"}>{text(row.fields.level)}</Badge></TableCell>
            <TableCell className="font-mono text-xs break-all whitespace-pre-wrap">{text(row.fields.message) || row.raw}</TableCell>
          </TableRow>)}</TableBody>
        </Table>}
      </CardContent>
    </Card>
  </div>;
}
