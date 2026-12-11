# Secrets and sensitive data lifecycle

**Consult when:** credentials, PII or confidential information.

## Decision and method

Inventory sensitive data and minimize its collection. Identify storage, access, transmission, logs, backups, caches and deletion. Keep credentials outside source and ordinary configuration, use appropriate platform secret storage, and separate environments and privileges. Plan rotation and revocation before compromise. Do not rely on redaction at one logging site if raw input is logged elsewhere. Use established cryptographic APIs with documented algorithms, key handling and secure defaults; do not create proprietary schemes. Retention, access and deletion requirements vary by domain and jurisdiction; confirm applicable obligations.

## Check the decision

Search generated artifacts, logs and test fixtures for secrets; test rotation and recovery. Verify access and deletion policies at each actual storage location.

## References and further reading

[secrets](https://cheatsheetseries.owasp.org/cheatsheets/Secrets_Management_Cheat_Sheet.html); [ssdf](https://csrc.nist.gov/pubs/sp/800/218/final). Adapt examples and mechanisms to the actual stack.
