//! `contract.v1` help conversions.

use contract::help::{
    HelpArticle, HelpBlock, HelpGroup, HelpHome, HelpLine, HelpLink, HelpPolicy, HelpPolicyLink,
    HelpResults, HelpRun, HelpSection, HelpTopic,
};

use crate::contract as p;
use crate::convert::common::{help_block_kind_in, help_block_kind_out};
use crate::convert::{ConvertError, ProtoWire, map_slice, map_vec, req};
use crate::validate as v;

impl ProtoWire for HelpRun {
    type Proto = p::HelpRun;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::HelpRun {
            text: Some(self.text.clone()),
            bold: self.bold,
            link: self.link.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::help_run(&wire)?;
        Ok(Self {
            text: req(wire.text, "HelpRun.text")?,
            bold: wire.bold,
            link: wire.link,
        })
    }
}

impl ProtoWire for HelpLine {
    type Proto = p::HelpLine;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::HelpLine {
            runs: map_slice(&self.runs, HelpRun::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::help_line(&wire)?;
        Ok(Self {
            runs: map_vec(wire.runs, HelpRun::from_proto)?,
        })
    }
}

impl ProtoWire for HelpBlock {
    type Proto = p::HelpBlock;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::HelpBlock {
            kind: Some(help_block_kind_out(self.kind)?),
            lines: map_slice(&self.lines, HelpLine::to_proto)?,
            tool: self.tool.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::help_block(&wire)?;
        Ok(Self {
            kind: help_block_kind_in(req(wire.kind, "HelpBlock.kind")?)?,
            lines: map_vec(wire.lines, HelpLine::from_proto)?,
            tool: wire.tool,
        })
    }
}

impl ProtoWire for HelpSection {
    type Proto = p::HelpSection;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::HelpSection {
            title: self.title.clone(),
            folded: self.folded,
            blocks: map_slice(&self.blocks, HelpBlock::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::help_section(&wire)?;
        Ok(Self {
            title: wire.title,
            folded: wire.folded,
            blocks: map_vec(wire.blocks, HelpBlock::from_proto)?,
        })
    }
}

impl ProtoWire for HelpLink {
    type Proto = p::HelpLink;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::HelpLink {
            slug: Some(self.slug.clone()),
            title: Some(self.title.clone()),
            summary: self.summary.clone(),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::help_link(&wire)?;
        Ok(Self {
            slug: req(wire.slug, "HelpLink.slug")?,
            title: req(wire.title, "HelpLink.title")?,
            summary: wire.summary,
        })
    }
}

impl ProtoWire for HelpGroup {
    type Proto = p::HelpGroup;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::HelpGroup {
            id: Some(self.id.clone()),
            title: Some(self.title.clone()),
            articles: map_slice(&self.articles, HelpLink::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::help_group(&wire)?;
        Ok(Self {
            id: req(wire.id, "HelpGroup.id")?,
            title: req(wire.title, "HelpGroup.title")?,
            articles: map_vec(wire.articles, HelpLink::from_proto)?,
        })
    }
}

impl ProtoWire for HelpTopic {
    type Proto = p::HelpTopic;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::HelpTopic {
            id: Some(self.id.clone()),
            title: Some(self.title.clone()),
            groups: map_slice(&self.groups, HelpGroup::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::help_topic(&wire)?;
        Ok(Self {
            id: req(wire.id, "HelpTopic.id")?,
            title: req(wire.title, "HelpTopic.title")?,
            groups: map_vec(wire.groups, HelpGroup::from_proto)?,
        })
    }
}

impl ProtoWire for HelpPolicyLink {
    type Proto = p::HelpPolicyLink;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::HelpPolicyLink {
            id: Some(self.id.clone()),
            title: Some(self.title.clone()),
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::help_policy_link(&wire)?;
        Ok(Self {
            id: req(wire.id, "HelpPolicyLink.id")?,
            title: req(wire.title, "HelpPolicyLink.title")?,
        })
    }
}

impl ProtoWire for HelpHome {
    type Proto = p::HelpHome;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::HelpHome {
            topics: map_slice(&self.topics, HelpTopic::to_proto)?,
            popular: map_slice(&self.popular, HelpLink::to_proto)?,
            policies: map_slice(&self.policies, HelpPolicyLink::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::help_home(&wire)?;
        Ok(Self {
            topics: map_vec(wire.topics, HelpTopic::from_proto)?,
            popular: map_vec(wire.popular, HelpLink::from_proto)?,
            policies: map_vec(wire.policies, HelpPolicyLink::from_proto)?,
        })
    }
}

impl ProtoWire for HelpArticle {
    type Proto = p::HelpArticle;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::HelpArticle {
            slug: Some(self.slug.clone()),
            title: Some(self.title.clone()),
            sections: map_slice(&self.sections, HelpSection::to_proto)?,
            related: map_slice(&self.related, HelpLink::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::help_article(&wire)?;
        Ok(Self {
            slug: req(wire.slug, "HelpArticle.slug")?,
            title: req(wire.title, "HelpArticle.title")?,
            sections: map_vec(wire.sections, HelpSection::from_proto)?,
            related: map_vec(wire.related, HelpLink::from_proto)?,
        })
    }
}

impl ProtoWire for HelpPolicy {
    type Proto = p::HelpPolicy;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::HelpPolicy {
            id: Some(self.id.clone()),
            title: Some(self.title.clone()),
            updated: self.updated.clone(),
            sections: map_slice(&self.sections, HelpSection::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::help_policy(&wire)?;
        Ok(Self {
            id: req(wire.id, "HelpPolicy.id")?,
            title: req(wire.title, "HelpPolicy.title")?,
            updated: wire.updated,
            sections: map_vec(wire.sections, HelpSection::from_proto)?,
        })
    }
}

impl ProtoWire for HelpResults {
    type Proto = p::HelpResults;

    fn to_proto(&self) -> Result<Self::Proto, ConvertError> {
        Ok(p::HelpResults {
            articles: map_slice(&self.articles, HelpLink::to_proto)?,
        })
    }

    fn from_proto(wire: Self::Proto) -> Result<Self, ConvertError> {
        v::help_results(&wire)?;
        Ok(Self {
            articles: map_vec(wire.articles, HelpLink::from_proto)?,
        })
    }
}
