// Baseline load test for Dividex billing API
// Run with: k6 run tests/load/baseline.js -e BASE_URL=http://localhost:3000

import http from 'k6/http';
import { check, sleep } from 'k6';
import { Rate, Trend } from 'k6/metrics';

export const options = {
  stages: [
    { duration: '30s', target: 10 },   // Ramp up to 10 VUs
    { duration: '1m', target: 50 },    // Stay at 50 VUs
    { duration: '30s', target: 100 },  // Ramp up to 100 VUs
    { duration: '2m', target: 100 },   // Stay at 100 VUs
    { duration: '30s', target: 0 },    // Ramp down
  ],
  thresholds: {
    http_req_duration: ['p(95)<500', 'p(99)<1000'],
    http_req_failed: ['rate<0.01'],
    checks: ['rate>0.99'],
  },
};

const BASE_URL = __ENV.BASE_URL || 'http://localhost:3000';
const BILLING_BASE = `${BASE_URL}/api/v1`;

const errorRate = new Rate('errors');
const billCreateDuration = new Trend('bill_create_duration');
const billListDuration = new Trend('bill_list_duration');

export default function () {
  const headers = {
    'Content-Type': 'application/json',
    'Authorization': `Bearer ${__ENV.ACCESS_TOKEN || 'test-token'}`,
  };

  // 1. List bills
  const listStart = new Date();
  const listRes = http.get(`${BILLING_BASE}/bills`, { headers });
  billListDuration.add(new Date() - listStart);
  check(listRes, { 'list bills status 200': (r) => r.status === 200 });
  errorRate.add(listRes.status !== 200);

  sleep(1);

  // 2. Create bill
  const billPayload = JSON.stringify({
    household_id: __ENV.HOUSEHOLD_ID || '00000000-0000-0000-0000-000000000001',
    name: `Test Bill ${__VU}-${__ITER}`,
    category: 'Market',
    period_start: '2025-01-01',
    period_end: '2025-01-31',
    total_amount: { cents: 10000 },
    notes: 'Load test bill',
    items: [
      { description: 'Item 1', quantity: 1, unit_price: { cents: 5000 }, category: 'Food', split_method: 'PerItem' },
      { description: 'Item 2', quantity: 2, unit_price: { cents: 2500 }, category: 'Beverage', split_method: 'PerItem' },
    ],
  });

  const createStart = new Date();
  const createRes = http.post(`${BILLING_BASE}/bills`, billPayload, { headers });
  billCreateDuration.add(new Date() - createStart);
  check(createRes, { 'create bill status 201': (r) => r.status === 201 });
  errorRate.add(createRes.status !== 201);

  sleep(1);

  // 3. Get bill details (if created)
  if (createRes.status === 201) {
    const bill = createRes.json();
    if (bill && bill.data && bill.data.id) {
      const getRes = http.get(`${BILLING_BASE}/bills/${bill.data.id}`, { headers });
      check(getRes, { 'get bill status 200': (r) => r.status === 200 });
      errorRate.add(getRes.status !== 200);
    }
  }

  sleep(1);
}

export function handleSummary(data) {
  return {
    'stdout': textSummary(data, { indent: ' ', enableColors: true }),
    'summary.json': JSON.stringify(data),
  };
}

function textSummary(data, options) {
  // Simple text summary
  let out = '\n=== Load Test Summary ===\n';
  for (const [metric, values] of Object.entries(data.metrics)) {
    out += `${metric}: ${JSON.stringify(values.values, null, 2)}\n`;
  }
  return out;
}