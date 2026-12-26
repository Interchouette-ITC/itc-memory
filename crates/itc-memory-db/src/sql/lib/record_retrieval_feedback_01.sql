INSERT INTO retrieval_feedback (
    id,
    retrieval_id,
    vote,
    note,
    source
)
VALUES ($1, $2, $3, $4, $5)
