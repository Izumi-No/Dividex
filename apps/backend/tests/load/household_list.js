// Household module - list_households pagination test
import http from 'k6/http';
import { check } from 'k6';
import { Rate, Trend } from 'k6/metrics';

const errorRate = new Rate('errors');
const listDuration = new Trend('list_duration');

export const options = {
  stages: [
    { duration: '10s', target: 50 },
    { duration: '30s', target: 100 },
    { duration: '10s', target: 200 },
    { duration: '10s', target: 0 },
  ],
  thresholds: {
    http_req_duration: ['p(95)<1000'],
    http_req_failed: ['rate<0.02'],
    errors: ['rate<0.02'],
  },
};

const BASE_URL = __ENV.BASE_URL || 'http://localhost:3000';

// Pre-register user, login, and create households in setup
export function setup() {
  const email = `household-list-test@test.com`;
  const password = 'password123';
  
  http.post(`${BASE_URL}/auth/register`, JSON.stringify({ email, password }), {
    headers: { 'Content-Type': 'application/json' },
  });
  const loginRes = http.post(`${BASE_URL}/auth/login`, JSON.stringify({ email, password }), {
    headers: { 'Content-Type': 'application/json' },
  });
  
  if (loginRes.status !== 200) return { users: [] };
  
  const tokens = loginRes.json();
  const accessToken = tokens.access_token;
  
  // Create 50 households
  for (let i = 0; i < 50; i++) {
    http.post(`${BASE_URL}/api/v1/households`, JSON.stringify({ 
      name: `Test Household ${i}` 
    }), {
      headers: { 
        'Content-Type': 'application/json',
        'Authorization': `Bearer ${accessToken}`
      },
    });
  }
  
  return { access_token: accessToken };
}

export default function (data) {
  if (!data.access_token) return;
  
  const start = new Date();
  const res = http.get(`${BASE_URL}/api/v1/households?limit=20`, {
    headers: { 'Authorization': `Bearer ${data.access_token}` },
  });
  listDuration.add(new Date() - start);
  errorRate.add(res.status !== 200);
  check(res, { 'list 200': (r) => r.status === 200 });
}

export function handleSummary(data) {
  return { 'stdout': textSummary(data) };
}

function textSummary(data) {
  const { metrics } = data;
  let out = '\n=== HOUSEHOLD LIST TEST ===\n';
  if (metrics.list_duration) {
    const m = metrics.list_duration;
    out += `list: avg=${m.values.avg.toFixed(0)}ms p(95)=${m.values['p(95)'].toFixed(0)}ms max=${m.values.max.toFixed(0)}ms\n`;
  }
  if (metrics.http_req_duration) {
    const m = metrics.http_req_duration;
    out += `http_req_duration: avg=${m.values.avg.toFixed(0)}ms p(95)=${m.values['p(95)'].toFixed(0)}ms max=${m.values.max.toFixed(0)}ms\n`;
  }
  if (metrics.errors) {
    out += `error_rate: ${(metrics.errors.values.rate * 100).toFixed(2)}%\n`;
  }
  return out;
}