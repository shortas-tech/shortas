import React from 'react';
import './App.css';
import Header from './components/Header';
import Hero from './components/Hero';
import Conversions from './components/Conversions';
import Agencies from './components/Agencies';
import Features from './components/Features';
import AiAssistants from './components/AiAssistants';
import HowItWorks from './components/HowItWorks';
import Pricing from './components/Pricing';
import Faq from './components/Faq';
import OpenSource from './components/OpenSource';
import ClosingCta from './components/ClosingCta';
import Footer from './components/Footer';

function App() {
  return (
    <div className="App">
      <Header />
      <Hero />
      <Conversions />
      <Agencies />
      <Features />
      <AiAssistants />
      <HowItWorks />
      <Pricing />
      <Faq />
      <OpenSource />
      <ClosingCta />
      <Footer />
    </div>
  );
}

export default App;
