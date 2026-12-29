# Tasks

## 1. Domain Verifier

- [x] 1.1 Add the optional setting `dns.target_name`, without surrounding spaces and trailing dot, empty meaning none; return it with the DNS configuration
- [x] 1.2 Test the check with the real lookup against a small DNS server in the test: a CNAME to an allowed address, to another one, and to a name without addresses

## 2. Management API

- [x] 2.1 Pass the target name on in the DNS configuration and in an administrator's view of a domain; accept a Domain Verifier that doesn't send it

## 3. Dashboard and admin panel

- [x] 3.1 Show the CNAME, the part for root domains, and the A record only as the last choice; keep today's instructions without a target name; update the steps in the dialog for adding a domain
- [x] 3.2 Reword the reasons for a domain that doesn't point to us, in both apps
- [x] 3.3 Show the target name on a domain's page in the admin panel
- [x] 3.4 Look at the dashboard in a browser, on a wide and a narrow screen

## 4. Guide and documentation

- [x] 4.1 Rewrite "Your own domain" for the three cases, with the providers checked, the proxy kept off, and the new status texts
- [x] 4.2 Update the drawing, and take the screenshot of the DNS records again
- [x] 4.3 Add the setting to both Hetzner setups, with a warning in the deploy script, and to the DNS sections of their READMEs: the target name, its short lifetime, CAA and IPv6
- [x] 4.4 Update the architecture, Management API and AWS settings pages

## 5. Final check

- [x] 5.1 Run all tests and checks of the changed parts
- [x] 5.2 Run the real Domain Verifier and Management API with a target name, and read the DNS configuration through them
