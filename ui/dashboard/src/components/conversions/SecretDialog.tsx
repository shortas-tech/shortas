import React from 'react';
import Dialog from '../Dialog';
import Snippet from './Snippet';

/** The only place a secret key is shown. It is kept in memory until closed. */
const SecretDialog: React.FC<{ secret: string; onClose: () => void }> = ({ secret, onClose }) => (
  <Dialog
    title="Secret key"
    width={560}
    footer={<button type="button" className="btn btn-primary" onClick={onClose}>I have copied it</button>}
  >
    <div className="alert alert-warning">
      Copy it now. It is shown only once. Use it on your server and never in a page or app.
    </div>
    <Snippet label="secret key" code={secret} />
  </Dialog>
);

export default SecretDialog;
