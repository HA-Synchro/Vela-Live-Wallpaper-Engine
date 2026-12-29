import { createRoot } from 'react-dom/client';

import App from './App';
import './styles/app.css';

const container = document.getElementById('root');
if (!container) throw new Error('Vela UI could not find the root element.');

createRoot(container).render(<App />);
