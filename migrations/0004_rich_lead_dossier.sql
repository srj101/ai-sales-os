-- AI Sales OS: Rich Lead Dossier Fields (phone, source, pain point, pitch, buyer rationale)

ALTER TABLE companies ADD COLUMN phone TEXT;
ALTER TABLE companies ADD COLUMN primary_email TEXT;
ALTER TABLE companies ADD COLUMN collection_source TEXT;
ALTER TABLE companies ADD COLUMN business_summary TEXT;
ALTER TABLE companies ADD COLUMN pain_point TEXT;
ALTER TABLE companies ADD COLUMN pitch_summary TEXT;
ALTER TABLE companies ADD COLUMN buyer_reason TEXT;

ALTER TABLE contacts ADD COLUMN phone TEXT;
