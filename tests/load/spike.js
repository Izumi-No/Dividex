// Spike load test for Dividex billing API
// Simulates sudden traffic spikes
// Run with: k6 run tests/load/spike.js -e BASE_URL=http://localhost:3000

import http from 'k6/http';
import { check, sleep } from 'k6';
import { Rate, Trend } from 'k6/metrics';

export const options = {
  stages: [
    { duration: '10s', target: 10 },   // Normal load
    { duration: '30s', target: 500 },  // Spike to 500 VUs
    { duration: '1m', target: 500 },   // Sustain spike
    { duration: '30s', target: 10 },   // Drop back to normal
    { duration: '30s', target: 0 },    // Ramp down
  ],
  thresholds: {
    http_req_duration: ['p(95)<2000', 'p(99)<5000'], // Higher latency allowed during spike
    http_req_failed: ['rate<0.05'],                  // 5% error rate allowed during spike
  },
};

const BASE_URL = __ENV.BASE_URL || 'http://localhost:3000';
const BILLING_BASE = `${BASE_URL}/api/v1`;

const errorRate = new Rate('errors');

export default function () {
  const headers = {
    'Content-Type': 'application/json',
    'Authorization': `Bearer ${__ENV.ACCESS_TOKEN || 'test-token'}`,
  };

  // Mix of read and write operations
  const operation = Math.random() < 0.7 ? 'read' : 'write';

  if (operation === 'read') {
    // List bills
    const listRes = http.get(`${BILLING_BASE}/bills`, { headers });
    check(listRes, { 'list bills status 200': (r) => r.status === 200 });
    errorRate.add(listRes.status !== 200);
  } else {
    // Create bill
    const billPayload = JSON.stringify({
      household_id: __ENV.HOUSEHOLD_ID || '00000000-0000-0000-0000-000000000001',
      name: `Spike Test Bill ${__VU}-${__ITER}`,
      category: 'UtilityElectricity',
      period_start: '2025-01-01',
      period_end: '2025-01-31',
      total_amount: { cents: 50000 },
      notes: 'Spike test bill',
      items: [
        { description: 'Electricity', quantity: 1, unit_price: { cents: 50000 }, category: 'Other' },
      ],
    });

    const createRes = http.post(`${BILLING_BASE}/bills`, billPayload, { headers });
    check(createRes, { 'create bill status 201': (r) => r.status === 201 });
    errorRate.add(createRes.status !== 201);
  }

  sleep(Math.random() * 2 + 0.5);
}