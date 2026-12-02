import express from 'express';
import cors from 'cors';
import morgan from 'morgan';
import path from 'path';
import { fileURLToPath } from 'url';
import { exec } from 'child_process';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

const app = express();
app.use(cors());
app.use(morgan('dev'));

const root = path.resolve(__dirname, '..');
const dataDir = path.join(root, 'data');
const vizDir = path.join(root, 'visualizer');

// V2 visualization is now merged into the main page

app.use('/data', express.static(dataDir, { cacheControl: false, etag: false, lastModified: false }));
app.use('/', express.static(vizDir, { cacheControl: false, etag: false, lastModified: false }));

// Kill endpoint to terminate all conscious-wave-sim processes
app.post('/kill', (req, res) => {
  console.log('Kill endpoint called - terminating all conscious-wave-sim processes...');
  
  // Find and kill all conscious-wave-sim processes
  exec('pkill -f conscious-wave-sim', (error, stdout, stderr) => {
    if (error) {
      console.log('No conscious-wave-sim processes found or error:', error.message);
    } else {
      console.log('Successfully terminated conscious-wave-sim processes');
    }
  });
  
  // Also kill the Node.js server itself
  res.json({ message: 'Simulation terminated' });
  
  // Give a moment for the response to be sent, then exit
  setTimeout(() => {
    console.log('Shutting down server...');
    process.exit(0);
  }, 100);
});

const port = process.env.PORT || 8080;
app.listen(port, () => {
  console.log(`WavePSI model demo server running at http://localhost:${port}`);
});

