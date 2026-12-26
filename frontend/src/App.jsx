import { Link, Route, Routes } from 'react-router-dom';

function Home() { return <main><h1>INVOA Agent</h1><p>Frontend React siap digunakan.</p><Link to="/health">Health check</Link></main>; }
function Health() { return <main><h1>Health Check</h1><p>Frontend berjalan dengan baik.</p><Link to="/">Kembali</Link></main>; }

export default function App() {
  return <Routes><Route path="/" element={<Home />} /><Route path="/health" element={<Health />} /></Routes>;
}

