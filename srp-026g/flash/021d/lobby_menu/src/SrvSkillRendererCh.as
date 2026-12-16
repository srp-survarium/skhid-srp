package
{
   import flash.events.MouseEvent;
   import flash.text.TextFormat;
   import flash.text.TextFormatAlign;
   import survarium.buttons.SkillListRenderer;

   public dynamic class SrvSkillRendererCh extends SkillListRenderer
   {
      // Scaleform does not bind a named raw SWF shape to an AS field.
      // Keep the 0.21 hover artwork in its own movie clip below the icon.
      private var highlight:PerkHighlight = new PerkHighlight();

      override protected function configUI() : void
      {
         super.configUI();
         // Keep the entire cell clickable while framing only its artwork.
         graphics.beginFill(0,.01);
         graphics.drawRect(-18,-12,117,125);
         graphics.endFill();
         highlight.x = 2;
         highlight.y = -9;
         highlight.width = highlight.height = 77;
         addChildAt(highlight,getChildIndex(iconContainer));
         highlight.visible = false;
         // SkillListRenderer uses these clips to track hover and rank
         // availability. Only the perk frame provides visible feedback.
         background.visible = false;
         hoverSprite.alpha = overSprite.alpha = 0;
         iconContainer.mask = null;
         iconContainer.maskSprite.visible = false;
         textFieldLabel.autoSize = "none";
         textFieldLabel.x = -15;
         textFieldLabel.multiline = true;
         textFieldLabel.wordWrap = true;
         textFieldLabel.width = 111;
         textFieldLabel.height = 33;
         textFieldLevel.visible = false;
         // Dimmed art and the tier gauge already show missing points.
         // Keep the central lock for conflicts and blocked refunds.
         lockSprite.alpha = 0;
      }

      override protected function updateData() : void
      {
         super.updateData();
         if (!_data) return;
         textFieldLabel.x = -15;
         textFieldLabel.width = 111;
         var font:TextFormat = textFieldLabel.defaultTextFormat;
         font.align = TextFormatAlign.CENTER;
         font.color = enabled ? 0xEEEDE8 : 0xACAFAA;
         for (var size:int = 15; size >= 11; --size)
         {
            font.size = size;
            textFieldLabel.setTextFormat(font);
            if (textFieldLabel.textHeight <= 30 && textFieldLabel.textWidth <= 107) break;
         }
         textFieldLabel.y = 77 + Math.floor((30 - textFieldLabel.textHeight) / 2);
         iconContainer.alpha = enabled ? 1 : .65;
         highlight.visible = enabled && overSprite.visible;
      }

      override protected function handleMouseRollOver(event:MouseEvent) : void
      {
         super.handleMouseRollOver(event);
         highlight.visible = overSprite.visible;
      }

      override protected function handleMouseRollOut(event:MouseEvent) : void
      {
         super.handleMouseRollOut(event);
         highlight.visible = false;
      }
   }
}
