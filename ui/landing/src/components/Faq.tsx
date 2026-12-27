import React from 'react';
import './Faq.css';
import { ChevronDownIcon } from './Icons';

// These answers restate rules from openspec/specs/billing/spec.md,
// openspec/specs/plan-enforcement/spec.md and, for AI assistants,
// openspec/specs/mcp-server/spec.md. Update them when those change.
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
    question: 'What happens when I cancel?',
    answer:
      'You keep your plan until the end of the period you paid for, then move to Free. Conversion tracking and AI assistants are paused, and links, domains, workspaces and members above the Free limits are suspended, not deleted. Suspended links stop redirecting until you upgrade again. The oldest ones stay active, and you can choose others instead.',
  },
  {
    question: 'Can I change between Pro and Agency?',
    answer:
      'Yes, from the dashboard. An upgrade applies at once, and you pay the difference for the rest of the month. A downgrade applies at the next renewal, so you keep what you paid for until then.',
  },
  {
    question: 'Do the people I invite have to pay?',
    answer:
      'No. The plan of the workspace owner applies in the workspace, so on Pro or Agency your teammates and clients can work with everything in it, including conversion tracking. The exception is AI assistants: each person who wants to connect one needs a paid plan of their own.',
  },
  {
    question: 'How does payment work?',
    answer:
      'Pro and Agency are billed monthly through Polar, which takes the payment and handles VAT and other sales tax. You can change your card, get invoices and cancel from the dashboard.',
  },
];

const Faq: React.FC = () => {
  return (
    <section id="faq" className="faq section">
      <div className="container">
        <div className="faq-layout">
          <div className="faq-intro">
            <div className="section-eyebrow-row">
              <span className="section-eyebrow">FAQ</span>
            </div>
            <h2 className="section-title">Good to know before you start</h2>
            <p className="section-subtitle">
              Clear answers about limits, team billing and cancellations.
            </p>
          </div>

          <div className="faq-list">
            {QUESTIONS.map((item) => (
              <details key={item.question} className="faq-item">
                <summary>
                  {item.question}
                  <ChevronDownIcon width={18} height={18} className="faq-chevron" aria-hidden="true" />
                </summary>
                <p>{item.answer}</p>
              </details>
            ))}
          </div>
        </div>
      </div>
    </section>
  );
};

export default Faq;
