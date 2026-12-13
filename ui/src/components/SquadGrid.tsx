import {
  createColumnHelper,
  flexRender,
  getCoreRowModel,
  getFilteredRowModel,
  getSortedRowModel,
  useReactTable,
  type SortingState,
} from "@tanstack/react-table";
import { useVirtualizer } from "@tanstack/react-virtual";
import { useRef, useState } from "react";

import { createSquad, formatMoney, type Player, type Position } from "../lib/squad";

const squad = createSquad();

const positionTone: Record<Position, string> = {
  GK: "border-amber-400/40 bg-amber-400/10 text-amber-300",
  DC: "border-sky-400/35 bg-sky-400/10 text-sky-300",
  DL: "border-sky-400/35 bg-sky-400/10 text-sky-300",
  DR: "border-sky-400/35 bg-sky-400/10 text-sky-300",
  DM: "border-emerald-400/35 bg-emerald-400/10 text-emerald-300",
  MC: "border-emerald-400/35 bg-emerald-400/10 text-emerald-300",
  ML: "border-emerald-400/35 bg-emerald-400/10 text-emerald-300",
  MR: "border-emerald-400/35 bg-emerald-400/10 text-emerald-300",
  AM: "border-fuchsia-400/35 bg-fuchsia-400/10 text-fuchsia-300",
  ST: "border-rose-400/35 bg-rose-400/10 text-rose-300",
};

function abilityTone(value: number): string {
  if (value >= 150) return "text-amber-300";
  if (value >= 125) return "text-emerald-300";
  return "text-slate-400";
}

function Meter({ value, max = 10 }: { value: number; max?: number }) {
  return (
    <span className="inline-flex items-center gap-[2px]" aria-hidden="true">
      {Array.from({ length: max }, (_, index) => (
        <span
          key={index}
          className={`h-2.5 w-[3px] ${
            index < value ? "bg-emerald-400" : "bg-pitch-600"
          }`}
        />
      ))}
    </span>
  );
}

const columnHelper = createColumnHelper<Player>();

const columns = [
  columnHelper.accessor("name", {
    header: "Player",
    cell: (info) => (
      <div className="flex items-center gap-2">
        <span className="text-[10px] text-slate-600">
          {String(info.row.original.id).padStart(3, "0")}
        </span>
        <span className="truncate font-medium text-slate-200">{info.getValue()}</span>
      </div>
    ),
  }),
  columnHelper.accessor("position", {
    header: "Pos",
    cell: (info) => (
      <span
        className={`inline-flex min-w-7 justify-center border px-1 py-0.5 text-[10px] tracking-wider ${
          positionTone[info.getValue()]
        }`}
      >
        {info.getValue()}
      </span>
    ),
  }),
  columnHelper.accessor("age", {
    header: "Age",
    cell: (info) => <span className="tabular-nums text-slate-400">{info.getValue()}</span>,
  }),
  columnHelper.accessor("ca", {
    header: "CA",
    cell: (info) => (
      <span className={`tabular-nums font-semibold ${abilityTone(info.getValue())}`}>
        {info.getValue()}
      </span>
    ),
  }),
  columnHelper.accessor("pa", {
    header: "PA",
    cell: (info) => (
      <span className="tabular-nums text-slate-500">{info.getValue()}</span>
    ),
  }),
  columnHelper.accessor("form", {
    header: "Form",
    cell: (info) => (
      <div className="flex items-center gap-2">
        <Meter value={info.getValue()} />
        <span className="w-3 tabular-nums text-[10px] text-slate-500">{info.getValue()}</span>
      </div>
    ),
  }),
  columnHelper.accessor("value", {
    header: "Value",
    cell: (info) => (
      <span className="tabular-nums text-amber-200/90">{formatMoney(info.getValue())}</span>
    ),
  }),
];

export function SquadGrid() {
  const [sorting, setSorting] = useState<SortingState>([{ id: "ca", desc: true }]);
  const [filter, setFilter] = useState("");
  const scrollRef = useRef<HTMLDivElement>(null);

  const table = useReactTable({
    data: squad,
    columns,
    state: { sorting, globalFilter: filter },
    onSortingChange: setSorting,
    onGlobalFilterChange: setFilter,
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
    getFilteredRowModel: getFilteredRowModel(),
    globalFilterFn: "includesString",
  });

  const rows = table.getRowModel().rows;
  const visibleColumns = table.getVisibleLeafColumns().length;

  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => 34,
    overscan: 12,
  });

  const virtualRows = virtualizer.getVirtualItems();
  const paddingTop = virtualRows[0]?.start ?? 0;
  const paddingBottom =
    virtualRows.length > 0
      ? virtualizer.getTotalSize() - (virtualRows[virtualRows.length - 1]?.end ?? 0)
      : 0;

  return (
    <section className="border border-pitch-line bg-pitch-900/80">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-pitch-line px-3 py-2">
        <div className="flex items-baseline gap-3">
          <h2 className="text-[11px] font-semibold tracking-[0.22em] text-slate-200">
            SQUAD REGISTER
          </h2>
          <span className="text-[10px] text-slate-500">
            {rows.length}/{squad.length} players
          </span>
        </div>
        <div className="flex items-center gap-3">
          <span className="hidden text-[10px] tracking-wider text-slate-600 sm:inline">
            CLICK HEADERS TO SORT · VIRTUALISED
          </span>
          <label className="flex items-center gap-2 border border-pitch-line bg-pitch-950 px-2 py-1 focus-within:border-emerald-400/40">
            <span className="text-[10px] tracking-wider text-slate-600">FILTER</span>
            <input
              value={filter}
              onChange={(event) => setFilter(event.target.value)}
              placeholder="name / pos"
              className="w-28 bg-transparent text-xs text-slate-200 outline-none placeholder:text-slate-700"
              aria-label="Filter squad"
            />
          </label>
        </div>
      </div>

      <div ref={scrollRef} className="h-[380px] overflow-auto">
        <table className="w-full border-collapse text-left text-xs">
          <thead className="sticky top-0 z-10 bg-pitch-850 shadow-[0_1px_0_0_var(--color-pitch-line)]">
            {table.getHeaderGroups().map((headerGroup) => (
              <tr key={headerGroup.id}>
                {headerGroup.headers.map((header) => {
                  const sorted = header.column.getIsSorted();
                  return (
                    <th
                      key={header.id}
                      scope="col"
                      className="h-8 px-3 text-[10px] font-medium tracking-[0.14em] text-slate-500"
                    >
                      {header.isPlaceholder ? null : (
                        <button
                          type="button"
                          onClick={header.column.getToggleSortingHandler()}
                          className="flex w-full items-center gap-1 text-left uppercase hover:text-emerald-300"
                          aria-label={`Sort by ${header.column.id}`}
                        >
                          {flexRender(header.column.columnDef.header, header.getContext())}
                          <span className={sorted ? "text-emerald-400" : "text-slate-700"}>
                            {sorted === "asc" ? "▲" : sorted === "desc" ? "▼" : "·"}
                          </span>
                        </button>
                      )}
                    </th>
                  );
                })}
              </tr>
            ))}
          </thead>
          <tbody>
            {paddingTop > 0 ? (
              <tr>
                <td colSpan={visibleColumns} style={{ height: paddingTop }} />
              </tr>
            ) : null}
            {virtualRows.map((virtualRow) => {
              const row = rows[virtualRow.index];
              if (!row) return null;
              return (
                <tr
                  key={row.id}
                  className="border-b border-pitch-line/60 transition-colors hover:bg-emerald-400/[0.04]"
                  style={{ height: virtualRow.size }}
                >
                  {row.getVisibleCells().map((cell) => (
                    <td key={cell.id} className="px-3 py-0 align-middle">
                      {flexRender(cell.column.columnDef.cell, cell.getContext())}
                    </td>
                  ))}
                </tr>
              );
            })}
            {paddingBottom > 0 ? (
              <tr>
                <td colSpan={visibleColumns} style={{ height: paddingBottom }} />
              </tr>
            ) : null}
            {rows.length === 0 ? (
              <tr>
                <td colSpan={visibleColumns} className="px-3 py-8 text-center text-slate-600">
                  No players match “{filter}”.
                </td>
              </tr>
            ) : null}
          </tbody>
        </table>
      </div>

      <div className="flex items-center justify-between border-t border-pitch-line px-3 py-1.5 text-[10px] text-slate-600">
        <span>DATASET: PHASE-1 PLACEHOLDER · DETERMINISTIC SEED 00F0017E</span>
        <span className="text-slate-500">
          CA /200 · PA /200 · FORM /10
        </span>
      </div>
    </section>
  );
}
