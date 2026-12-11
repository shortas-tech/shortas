import React from 'react';
import './Faq.css';

// These answers restate rules from openspec/specs/billing/spec.md and
// openspec/specs/plan-enforcement/spec.md. Update them when those change.
const QUESTIONS = [
  {
    question: 'What happens if I go over my monthly clicks?',
    answer:
      'Your links keep redirecting and every click is still recorded. Analytics are paused until the next calendar month, or until you upgrade. Then you can see everything, including the clicks made in the meantime.',
  },
  {
    question: 'What happens when I reach another limit?',
    answer:
      'Everything you already have keeps working. To add more links, domains, workspaces or members, upgrade or remove some first.',
  },
  {
    question: 'What happens when I cancel Pro?',
    answer:
      'You keep Pro until the end of the period you paid for, then move to Free. Conversion tracking pauses, and links, domains, workspaces and members above the Free limits are suspended, not deleted. Suspended links stop redirecting until you upgrade again. The oldest ones stay active, and you can choose others instead.',
  },
  {
    question: 'Do the people I invite have to pay?',
    answer:
      'No. The plan of the workspace owner applies to everyone in the workspace. If you are on Pro, your teammates and clients get Pro features in your workspaces without a plan of their own.',
  },
  {
    question: 'How does payment work?',
    answer:
      'Pro is billed monthly through Polar, which takes the payment and handles VAT and other sales tax. You can change your card, get invoices and cancel from the dashboard.',
  },
  {
    question: 'Can I host Shortas myself?',
    answer:
      'Yes. The code is open source under the MIT license, so you can run it on your own servers for free.',
  },
];

const Faq: React.FC = () => {
  return (
    <section id="faq" className="faq section">
      <div className="container">
        <span className="section-eyebrow">FAQ</span>
        <h2 className="section-title">Good to know before you start</h2>

        <div className="faq-list">
          {QUESTIONS.map((item) => (
            <details key={item.question} className="faq-item">
              <summary>{item.question}</summary>
              <p>{item.answer}</p>
            </details>
          ))}
        </div>
      </div>
    </section>
  );
};

export default Faq;
