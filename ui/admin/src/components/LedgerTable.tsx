/* The roles are stated on purpose: see below. */
/* eslint-disable jsx-a11y/no-redundant-roles */
import React from 'react';

export interface Column {
  name: string;
  num?: boolean;
  /** Share of the width. With one given, the columns keep their widths whatever they hold. */
  width?: string;
  /** Where the value goes when two share a column (see `pairs`). */
  area?: string;
}

interface Props {
  columns: Column[];
  /** On a tablet: the columns' widths, then the areas of the upper and lower line. */
  pairs?: [columns: string, upper: string, lower: string];
  /** Opens the page's content with the heavy rule: not inside a section. */
  opens?: boolean;
  children: React.ReactNode;
}

/** Only the tablet layout places cells, so index.css reads the area there. */
const placed = (area?: string) => (area ? ({ '--area': area } as React.CSSProperties) : undefined);

/**
 * A table whose rows become stacked lines on phones. That layout takes the
 * table's meaning away for some screen readers, so the parts state their role.
 */
const LedgerTable: React.FC<Props> = ({ columns, pairs, opens, children }) => {
  const names = ['ledger-table stacks', pairs && 'pairs', opens && 'opens', columns.some((c) => c.width) && 'fixed'];
  const style = pairs && { '--pairs-columns': pairs[0], '--pairs-areas': `"${pairs[1]}" "${pairs[2]}"` };
  return (
    <table className={names.filter(Boolean).join(' ')} role="table" style={style as React.CSSProperties}>
      <thead role="rowgroup">
        <tr role="row">
          {columns.map((c) => (
            <th
              key={c.name}
              role="columnheader"
              className={c.num ? 'num' : undefined}
              style={{ width: c.width, ...placed(c.area) }}
            >
              {c.name}
            </th>
          ))}
        </tr>
      </thead>
      <tbody role="rowgroup">{children}</tbody>
    </table>
  );
};

export const Row: React.FC<{ children: React.ReactNode }> = ({ children }) => <tr role="row">{children}</tr>;

interface CellProps {
  /** Shown beside the value on phones. The row's name has none. */
  label?: string;
  num?: boolean;
  /** Takes a whole line on phones. */
  wide?: boolean;
  area?: string;
  className?: string;
  children?: React.ReactNode;
}

export const Cell: React.FC<CellProps> = ({ label, num, wide, area, className, children }) => (
  <td
    role="cell"
    data-label={label}
    className={[num && 'num', wide && 'wide', className].filter(Boolean).join(' ') || undefined}
    style={placed(area)}
  >
    {children}
  </td>
);

/** What a cell shows when there is no value. */
export const None: React.FC = () => <span className="muted">—</span>;

export default LedgerTable;
