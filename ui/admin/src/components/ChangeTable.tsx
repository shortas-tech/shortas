import React from 'react';

export interface Change {
  /** What changes; a key is shown as code. */
  label: string;
  code?: boolean;
  before: string;
  after: string;
}

/** Values before and after a change that is not applied yet. */
const ChangeTable: React.FC<{ heading: string; changes: Change[] }> = ({ heading, changes }) => (
  <table className="ledger-table">
    <thead>
      <tr>
        <th>{heading}</th>
        <th>Now</th>
        <th>After</th>
      </tr>
    </thead>
    <tbody>
      {changes.map((c) => (
        <tr key={c.label}>
          <td>{c.code ? <span className="address">{c.label}</span> : c.label}</td>
          <td className={c.code ? 'muted nowrap' : 'muted'}>{c.before}</td>
          <td className={c.code ? 'strong nowrap' : 'strong'}>{c.after}</td>
        </tr>
      ))}
    </tbody>
  </table>
);

export default ChangeTable;
