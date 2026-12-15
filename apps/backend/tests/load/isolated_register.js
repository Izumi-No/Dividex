// Isolated register test - measures Argon2 hash overhead
import http from 'k6/http';
import { check } from 'k6';
import { Rate, Trend } from 'k6/metrics';

const errorRate = new Rate('errors');
const registerDuration = new Trend('register_duration');

export const options = {
  stages: [
    { duration: '10s', target: 10 },
    { duration: '30s', target: 20 },
    { duration: '10s', target: 0 },
  ],
  thresholds: {
    errors: ['rate<0.05'],
  },
};

const BASE_URL = __ENV.BASE_URL || 'http://localhost:3000';

export default function () {
  const email = `iso-reg-${__VU}-${__ITER}@test.com`;
  const password = 'password123';

  const start = new Date();
  const res = http.post(`${BASE_URL}/auth/register`, JSON.stringify({ email, password }), {
    headers: { 'Content-Type': 'application/json' },
  });
  registerDuration.add(new Date() - start);
  errorRate.add(res.status !== 200);
  check(res, { 'register 200': (r) => r.status === 200 });
}

export function handleSummary(data) {
  return {
    'stdout': textSummary(data),
  };
}

function textSummary(data) {
  const { metrics } = data;
  let out = '\n=== ISOLATED REGISTER TEST ===\n';
  if (metrics.register_duration) {
    const m = metrics.register_duration;
    out += `register_duration: avg=${m.values.avg.toFixed(0)}ms p(95)=${m.values['p(95)'].toFixed(0)}ms max=${m.values.max.toFixed(0)}ms\n`;
  }
  if (metrics.errors) {
    out += `error_rate: ${(metrics.errors.values.rate * 100).toFixed(2)}%\n`;
  }
  return out;
}