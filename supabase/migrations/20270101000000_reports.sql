-- Error reports from the app. Only the function in functions/report reads and writes here:
-- row level security is on without a policy, and the public API keys have no grants.

create table reports (
  id bigint generated always as identity primary key,
  -- The day is enough to follow a problem and to delete the report in time.
  received_on date not null default current_date,
  -- The same for every report about the same place in the same version.
  problem text not null,
  version text not null,
  error text not null,
  body text not null check (length(body) <= 8000)
);
create index reports_received_on on reports (received_on);
create index reports_problem on reports (problem);

-- What to look at first.
create view problems with (security_invoker = true) as
  select problem, count(*) as reports, max(received_on) as last_on, min(received_on) as first_on,
         min(version) as version, min(error) as error, (array_agg(body order by id desc))[1] as latest
  from reports group by problem order by max(received_on) desc, count(*) desc;

alter table reports enable row level security;
revoke all on all tables in schema public from anon, authenticated;
revoke all on all sequences in schema public from anon, authenticated;
alter default privileges in schema public revoke all on tables from anon, authenticated;
alter default privileges in schema public revoke all on sequences from anon, authenticated;
