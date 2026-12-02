-- 审查摘要属于根请求观测；字段形状与 Rust PromptGuardAssessment 保持一致。
-- 不回填缺失的历史判定，不改动请求结算和计费。
CREATE FUNCTION prompt_guard_assessment_valid(document jsonb) RETURNS boolean
    LANGUAGE plpgsql IMMUTABLE PARALLEL SAFE
    AS $$
declare
  spec record;
  item jsonb;
  member jsonb;
  field text;
begin
  if jsonb_typeof(document) is distinct from 'object'
     or not (document ?& array['policyVersion','rulesVersion','normalizationVersion','mode','action','wouldAction','rawScore','signalScore','auditScore','decisionScore','categories','hits','coverage','localMs','totalMs','evaluationCount','reuseCount'])
     or document - array['policyVersion','rulesVersion','normalizationVersion','mode','action','wouldAction','rawScore','signalScore','auditScore','decisionScore','categories','hits','omittedHits','coverage','reasonCode','review','terminal','upstreamPolicy','localMs','totalMs','evaluationCount','reuseCount'] <> '{}'::jsonb then
    return false;
  end if;
  for spec in select * from (values
    ('policyVersion','string'), ('rulesVersion','string'), ('normalizationVersion','string'),
    ('mode','string'), ('action','string'), ('wouldAction','string'), ('coverage','string'),
    ('rawScore','number'), ('signalScore','number'), ('auditScore','number'), ('decisionScore','number'),
    ('localMs','number'), ('totalMs','number'), ('evaluationCount','number'), ('reuseCount','number'),
    ('categories','array'), ('hits','array')) as fields(name, kind) loop
    if jsonb_typeof(document -> spec.name) is distinct from spec.kind then return false; end if;
  end loop;
  if document ->> 'mode' not in ('enforce','observe')
     or document ->> 'action' not in ('disabled','allow','warn','block','coverage_error','unavailable','cancelled')
     or document ->> 'wouldAction' not in ('disabled','allow','warn','block','coverage_error','unavailable','cancelled')
     or document ->> 'coverage' not in ('complete','text_only','incomplete')
     or jsonb_array_length(document -> 'hits') > 1024 then return false; end if;
  for field in select unnest(array['rawScore','signalScore','auditScore','decisionScore','evaluationCount','reuseCount','omittedHits','localMs','totalMs']) loop
    item := document -> field;
    if item is null then continue; end if;
    if jsonb_typeof(item) <> 'number' or item #>> '{}' !~ '^[0-9]+$'
       or (item #>> '{}')::numeric > (case when field in ('localMs','totalMs') then 18446744073709551615 else 4294967295 end) then return false; end if;
  end loop;
  if document ? 'terminal' and jsonb_typeof(document -> 'terminal') <> 'boolean' then return false; end if;
  if document ? 'reasonCode' and jsonb_typeof(document -> 'reasonCode') not in ('string','null') then return false; end if;
  for member in select value from jsonb_array_elements(document -> 'categories') loop
    if jsonb_typeof(member) <> 'object'
       or not (member ?& array['category','rawScore','decisionScore','observationOnly'])
       or member - array['category','rawScore','decisionScore','observationOnly'] <> '{}'::jsonb
       or jsonb_typeof(member -> 'category') <> 'string'
       or jsonb_typeof(member -> 'observationOnly') <> 'boolean' then return false; end if;
    for field in select unnest(array['rawScore','decisionScore']) loop
      item := member -> field;
      if jsonb_typeof(item) <> 'number' or item #>> '{}' !~ '^[0-9]+$'
         or (item #>> '{}')::numeric > 4294967295 then return false; end if;
    end loop;
  end loop;
  for member in select value from jsonb_array_elements(document -> 'hits') loop
    if jsonb_typeof(member) <> 'object'
       or not (member ?& array['ruleId','category','origin','source','representation','weight','effectiveWeight','signalOnly','observationOnly'])
       or member - array['ruleId','category','origin','source','representation','weight','effectiveWeight','signalOnly','observationOnly'] <> '{}'::jsonb then return false; end if;
    for field in select unnest(array['ruleId','category','origin','source','representation']) loop
      if jsonb_typeof(member -> field) <> 'string' then return false; end if;
    end loop;
    for field in select unnest(array['signalOnly','observationOnly']) loop
      if jsonb_typeof(member -> field) <> 'boolean' then return false; end if;
    end loop;
    for field in select unnest(array['weight','effectiveWeight']) loop
      item := member -> field;
      if jsonb_typeof(item) <> 'number' or item #>> '{}' !~ '^[0-9]+$'
         or (item #>> '{}')::numeric > 4294967295 then return false; end if;
    end loop;
  end loop;
  member := document -> 'upstreamPolicy';
  if member is not null and member <> 'null'::jsonb then
    if jsonb_typeof(member) <> 'object'
       or not (member ?& array['code','recorded','lockApplied'])
       or member - array['code','recorded','lockApplied'] <> '{}'::jsonb
       or jsonb_typeof(member -> 'code') <> 'string'
       or member ->> 'code' not in ('cyber_policy','content_policy_violation','refusal')
       or jsonb_typeof(member -> 'recorded') <> 'boolean'
       or jsonb_typeof(member -> 'lockApplied') <> 'boolean' then return false; end if;
  end if;
  member := document -> 'review';
  if member is not null and member <> 'null'::jsonb then
    if jsonb_typeof(member) <> 'object'
       or not (member ?& array['result','thresholdBps','evaluatedCategories','inputChars','selectedBlocks','omittedBlocks','omittedChars','projection','redacted'])
       or member - array['result','confidenceBps','thresholdBps','evaluatedCategories','inputChars','selectedBlocks','omittedBlocks','omittedChars','projection','redacted','requestMode','categoryScores'] <> '{}'::jsonb then return false; end if;
    for field in select unnest(array['result','projection','requestMode']) loop
      if member ? field and jsonb_typeof(member -> field) <> 'string' then return false; end if;
    end loop;
    if jsonb_typeof(member -> 'redacted') <> 'boolean'
       or jsonb_typeof(member -> 'evaluatedCategories') <> 'array' then return false; end if;
    if exists(select 1 from jsonb_array_elements(member -> 'evaluatedCategories') value where jsonb_typeof(value) <> 'string') then return false; end if;
    for field in select unnest(array['confidenceBps','thresholdBps','inputChars','selectedBlocks','omittedBlocks','omittedChars']) loop
      item := member -> field;
      if field = 'confidenceBps' and (item is null or item = 'null'::jsonb) then continue; end if;
      if jsonb_typeof(item) <> 'number' or item #>> '{}' !~ '^[0-9]+$'
         or (item #>> '{}')::numeric > (case when field in ('confidenceBps','thresholdBps') then 10000 when field = 'omittedChars' then 18446744073709551615 else 4294967295 end) then return false; end if;
    end loop;
    item := member -> 'categoryScores';
    if item is not null then
      if jsonb_typeof(item) <> 'object' then return false; end if;
      for spec in select * from jsonb_each(item) loop
        if jsonb_typeof(spec.value) <> 'number' or spec.value #>> '{}' !~ '^[0-9]+$'
           or (spec.value #>> '{}')::numeric > 10000 then return false; end if;
      end loop;
    end if;
  end if;
  return true;
exception when invalid_text_representation or numeric_value_out_of_range then
  return false;
end;
$$;

-- 新证据仅存分块结构，旧 evidence 保留为历史预览，禁止推测其原始边界。
ALTER TABLE prompt_guard_candidates ADD COLUMN evidence_blocks jsonb;
CREATE FUNCTION prompt_guard_evidence_valid(blocks jsonb) RETURNS boolean
    LANGUAGE sql IMMUTABLE PARALLEL SAFE
    AS $$
    SELECT CASE WHEN jsonb_typeof(blocks) = 'array' THEN
      octet_length(blocks::text) <= 65536
      AND NOT EXISTS (SELECT 1 FROM jsonb_array_elements(blocks) item WHERE jsonb_typeof(item) <> 'string')
      AND (SELECT coalesce(sum(length(item #>> '{}')),0) + greatest(count(*) - 1, 0) <= 8192 FROM jsonb_array_elements(blocks) item)
    ELSE false END
    $$;
ALTER TABLE prompt_guard_candidates ADD CONSTRAINT prompt_guard_evidence_blocks_ck
    CHECK (evidence_blocks IS NULL OR prompt_guard_evidence_valid(evidence_blocks));
UPDATE prompt_guard_candidates SET evidence_quality = 'legacy', revision = revision + 1
    WHERE evidence IS NOT NULL AND evidence_quality = 'complete';

CREATE OR REPLACE FUNCTION model_request_observation_valid(document jsonb) RETURNS boolean
    LANGUAGE plpgsql IMMUTABLE PARALLEL SAFE
    AS $_$
declare
  spec record;
  item jsonb;
  number numeric;
begin
  if document is null or jsonb_typeof(document) <> 'object'
     or octet_length(document::text) > 1048576 then
    return false;
  end if;
  for spec in select * from (values
    ('{}'::text[], array['account','continuation','error','recovery','request','response','routing','scheduling','timings','transport','prompt_guard']::text[]),
    ('{request}'::text[], array['clientApiKeyNameSnapshot','clientIp','compact','configRevision','endpoint','protocol','reasoningEffort','reasoningPreset','thinkingMode','thinkingBudgetTokens','reasoningObserved','subagentKind','userAgent']::text[]),
    ('{account}'::text[], array['authenticationKind','email','name','planTypeSnapshot','notesSnapshot']::text[]),
    ('{routing}'::text[], array['groupNamesSnapshot','groupRefs','scope']::text[]),
    ('{error}'::text[], array['message','providerErrorCode','retryAfterMs']::text[]),
    ('{timings}'::text[], array['local','upstream']::text[]),
    ('{timings,local}'::text[], array['connectMs','firstEventMs','firstReasoningMs','firstTextMs','firstTokenMs','headersMs','latencyMs','transportDecisionWaitMs']::text[]),
    ('{timings,upstream}'::text[], array['processingMs','responseMs','apiOverheadMs','engineMs','engineIapiTtftMs','engineServiceTtftMs','engineIapiTbtMs','engineServiceTbtMs']::text[]),
    ('{scheduling}'::text[], array['accountSelectionWaitMs','admissionDecisionMs','capacityTotalSlots','capacityUsedSlots']::text[]),
    ('{transport}'::text[], array['connection','httpVersion','websocketPool']::text[]),
    ('{transport,connection}'::text[], array['ageMs','exitReason','id','idleMs']::text[]),
    ('{response}'::text[], array['responseModel']::text[]),
    ('{continuation}'::text[], array['previousResponseIdHash','unavailableReason']::text[]),
    ('{recovery}'::text[], array['retryDelayMs','totalLatencyMs']::text[])) as groups(path, allowed_keys) loop
    item := document #> spec.path;
    if item is not null and (jsonb_typeof(item) <> 'object' or item - spec.allowed_keys <> '{}'::jsonb) then
      return false;
    end if;
  end loop;
  for spec in select * from (values
    ('{request,configRevision}'::text[], 'number'),
    ('{request,protocol}'::text[], 'string'),
    ('{request,endpoint}'::text[], 'string'),
    ('{request,clientApiKeyNameSnapshot}'::text[], 'string'),
    ('{account,planTypeSnapshot}'::text[], 'string'),
    ('{account,notesSnapshot}'::text[], 'string'),
    ('{account,name}'::text[], 'string'),
    ('{account,email}'::text[], 'string'),
    ('{account,authenticationKind}'::text[], 'string'),
    ('{routing,scope}'::text[], 'string'),
    ('{routing,groupRefs}'::text[], 'array'),
    ('{routing,groupNamesSnapshot}'::text[], 'array'),
    ('{error,providerErrorCode}'::text[], 'string'),
    ('{error,message}'::text[], 'string'),
    ('{error,retryAfterMs}'::text[], 'number'),
    ('{request,clientIp}'::text[], 'string'),
    ('{request,userAgent}'::text[], 'string'),
    ('{request,reasoningEffort}'::text[], 'string'),
    ('{request,reasoningPreset}'::text[], 'string'),
    ('{request,thinkingMode}'::text[], 'string'),
    ('{request,thinkingBudgetTokens}'::text[], 'number'),
    ('{request,reasoningObserved}'::text[], 'boolean'),
    ('{request,subagentKind}'::text[], 'string'),
    ('{request,compact}'::text[], 'boolean'),
    ('{timings,local,transportDecisionWaitMs}'::text[], 'number'),
    ('{timings,local,connectMs}'::text[], 'number'),
    ('{timings,local,headersMs}'::text[], 'number'),
    ('{timings,local,firstEventMs}'::text[], 'number'),
    ('{timings,local,firstReasoningMs}'::text[], 'number'),
    ('{timings,local,firstTextMs}'::text[], 'number'),
    ('{timings,local,firstTokenMs}'::text[], 'number'),
    ('{timings,local,latencyMs}'::text[], 'number'),
    ('{timings,upstream,processingMs}'::text[], 'number'),
    ('{timings,upstream,apiOverheadMs}'::text[], 'milliseconds'),
    ('{timings,upstream,engineMs}'::text[], 'milliseconds'),
    ('{timings,upstream,engineIapiTtftMs}'::text[], 'milliseconds'),
    ('{timings,upstream,engineServiceTtftMs}'::text[], 'milliseconds'),
    ('{timings,upstream,engineIapiTbtMs}'::text[], 'milliseconds'),
    ('{timings,upstream,engineServiceTbtMs}'::text[], 'milliseconds'),
    ('{scheduling,admissionDecisionMs}'::text[], 'number'),
    ('{scheduling,accountSelectionWaitMs}'::text[], 'number'),
    ('{scheduling,capacityUsedSlots}'::text[], 'number'),
    ('{scheduling,capacityTotalSlots}'::text[], 'number'),
    ('{transport,httpVersion}'::text[], 'string'),
    ('{transport,websocketPool}'::text[], 'string'),
    ('{transport,connection,id}'::text[], 'string'),
    ('{transport,connection,exitReason}'::text[], 'string'),
    ('{transport,connection,ageMs}'::text[], 'number'),
    ('{transport,connection,idleMs}'::text[], 'number'),
    ('{response,responseModel}'::text[], 'string'),
    ('{continuation,previousResponseIdHash}'::text[], 'string'),
    ('{continuation,unavailableReason}'::text[], 'string'),
    ('{recovery,retryDelayMs}'::text[], 'number'),
    ('{recovery,totalLatencyMs}'::text[], 'number'),
    ('{timings,upstream,responseMs}'::text[], 'number')) as fields(path, kind) loop
    item := document #> spec.path;
    if item is null or item = 'null'::jsonb then continue; end if;
    if spec.kind = 'milliseconds' then
      if jsonb_typeof(item) <> 'number' then return false; end if;
      number := (item #>> '{}')::numeric;
      if number < 0 or number > 9223372036854775807 then return false; end if;
      continue;
    end if;
    if jsonb_typeof(item) <> spec.kind then return false; end if;
    if spec.kind = 'number' then
      number := (item #>> '{}')::numeric;
      if item #>> '{}' !~ '^[0-9]+$' or number > 9223372036854775807 then return false; end if;
    elsif spec.kind = 'array' then
      if exists (select 1 from jsonb_array_elements(item) member where jsonb_typeof(member) <> 'string') then return false; end if;
    end if;
  end loop;
  if (document #> '{request,configRevision}' is not null
          and document #> '{request,configRevision}' <> 'null'::jsonb
          and document #> '{request,compact}' in ('true'::jsonb, 'false'::jsonb)
          and coalesce(length(document #>> '{request,protocol}'), 0) > 0
          and coalesce(length(document #>> '{request,endpoint}'), 0) > 0
          and jsonb_typeof(document #> '{routing,scope}') = 'string'
          and jsonb_typeof(document #> '{routing,groupRefs}') = 'array'
          and jsonb_typeof(document #> '{routing,groupNamesSnapshot}') = 'array') is not true then
    return false;
  end if;
  if document #>> '{request,clientIp}' is not null then
    perform (document #>> '{request,clientIp}')::inet;
  end if;
  if document ? 'prompt_guard' and not prompt_guard_assessment_valid(document -> 'prompt_guard') then
    return false;
  end if;
  return true;
exception when invalid_text_representation or numeric_value_out_of_range then
  return false;
end;
$_$;
