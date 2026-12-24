Mutually exclusive 2–4 way switch (Reports Day/Week/Month).

```jsx
<SegmentedControl value="today" onChange={set} options={[{value:"today",label:"Day"},{value:"week",label:"Week"}]} />
```

Selected segment is solid `--primary-600`.
