import React from 'react';
import './App.css';
import ConsentBanner from './components/ConsentBanner';
import Header from './components/Header';
import Hero from './components/Hero';
import Conversions from './components/Conversions';
import Agencies from './components/Agencies';
import Features from './components/Features';
import AiAssistants from './components/AiAssistants';
import HowItWorks from './components/HowItWorks';
import Pricing from './components/Pricing';
import Faq from './components/Faq';
import ClosingCta from './components/ClosingCta';
import Footer from './components/Footer';

function App() {
  return (
    <div className="App">
      <ConsentBanner />
      <Header />
      <Hero />
      <Conversions />
      <Agencies />
      <Features />
      <AiAssistants />
      <HowItWorks />
      <Pricing />
      <Faq />
      <ClosingCta />
      <Footer />
    </div>
  );
}

export default App;
