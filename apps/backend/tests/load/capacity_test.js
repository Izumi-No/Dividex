// Capacity test - sustained load to measure max throughput
// Tests the full auth flow but with realistic think time
import http from 'k6/http';
import { check, sleep } from 'k6';
import { Rate, Trend } from 'k6/metrics';

const errorRate = new Rate('errors');
const loginDuration = new Trend('login_duration');
const meDuration = new Trend('me_duration');
const registerDuration = new Trend('register_duration');

export const options = {
  stages: [
    // Warm-up
    { duration: '30s', target: 25 },
    // Sustained load at target throughput
    { duration: '2m', target: 50 },
    { duration: '2m', target: 100 },
    { duration: '2m', target: 150 },
    { duration: '2m', target: 200 },
    // Cool down
    { duration: '30s', target: 0 },
  ],
  thresholds: {
    http_req_duration: ['p(99)<10000'],
    http_req_failed: ['rate<0.05'],
    errors: ['rate<0.05'],
  },
};

const BASE_URL = __ENV.BASE_URL || 'http://localhost:3000';

export default function () {
  const email = `cap-${__VU}-${__ITER}@test.com`;
  const password = 'password123';

  // Register
  let start = new Date();
  let res = http.post(`${BASE_URL}/auth/register`, JSON.stringify({ email, password }), {
    headers: { 'Content-Type': 'application/json' },
  });
  registerDuration.add(new Date() - start);
  errorRate.add(res.status !== 200);
  check(res, { 'register 200': (r) => r.status === 200 || r.status === 409 });

  // Login
  start = new Date();
  res = http.post(`${BASE_URL}/auth/login`, JSON.stringify({ email, password }), {
    headers: { 'Content-Type': 'application/json' },
  });
  loginDuration.add(new Date() - start);
  errorRate.add(res.status !== 200);
  check(res, { 'login 200': (r) => r.status === 200 });

  if (res.status !== 200) return;

  const tokens = res.json();

  // Me
  start = new Date();
  res = http.get(`${BASE_URL}/users/me`, {
    headers: { 'Authorization': `Bearer ${tokens.access_token}` },
  });
  meDuration.add(new Date() - start);
  errorRate.add(res.status !== 200);
  check(res, { 'me 200': (r) => r.status === 200 });

  sleep(2); // Realistic think time between requests
}

export function handleSummary(data) {
  return { 'stdout': textSummary(data), 'capacity_summary.json': JSON.stringify(data) };
}

function textSummary(data) {
  const { metrics } = data;
  let out = '\n=== CAPACITY TEST SUMMARY ===\n';
  
  if (metrics.http_req_duration) {
    const m = metrics.http_req_duration;
    out += `http_req_duration: avg=${m.values.avg.toFixed(0)}ms p(95)=${m.values['p(95)'].toFixed(0)}ms p(99)=${m.values['p(99)'].toFixed(0)}ms max=${m.values.max.toFixed(0)}ms\n`;
  }
  
  ['register_duration', 'login_duration', 'me_duration'].forEach(name => {
    const m = metrics[name];
    if (m) {
      out += `${name}: avg=${m.values.avg.toFixed(0)}ms p(95)=${m.values['p(95)'].toFixed(0)}ms max=${m.values.max.toFixed(0)}ms\n`;
    }
  });
  
  if (metrics.errors) {
    out += `error_rate: ${(metrics.errors.values.rate * 100).toFixed(2)}%\n`;
  }
  
  if (metrics.iterations) {
    out += `total_iterations: ${metrics.iterations.values.count}\n`;
    out += `iterations_per_sec: ${metrics.iterations.values.rate.toFixed(2)}\n`;
  }
  
  return out;
}