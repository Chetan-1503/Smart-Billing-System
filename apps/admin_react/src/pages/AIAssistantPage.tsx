import React from 'react';
import { AIChatPanel } from '../components/AIChatPanel';

export const AIAssistantPage: React.FC = () => (
  <div className="animate-fade-in" style={{ display: 'flex', flexDirection: 'column', height: 'calc(100vh - 120px)' }}>
    <AIChatPanel />
  </div>
);

export default AIAssistantPage;