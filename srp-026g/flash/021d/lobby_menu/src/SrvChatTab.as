package
{
   import flash.display.MovieClip;
   import survarium.chat.LobbyChatTab;

   // Keep the live channel, focus, history, drag and resize behavior. The
   // original title strip is masked independently of the nine-slice body.
   public dynamic class SrvChatTab extends LobbyChatTab
   {
      public var head_mc:MovieClip;

      public function SrvChatTab()
      {
         super();
         head_mc.mouseEnabled = head_mc.mouseChildren = false;
         labelTextField.textField.height = 32;
         text_inpput.actAsButton = true;
         text_inpput.maxChars = 120;
         text_inpput.text = "";
         text_inpput.textField.width -= 30;
         text_chat.editable = false;
         text_chat.minThumbSize = 15;
         text_chat.scrollBar = "SrvScrollBar";
         text_chat.thumbOffset = {top:0,bottom:0};
         text_chat.text = "";
         dragger2.scaleX = dragger2.scaleY = dragger3.scaleX = dragger3.scaleY = 0.5;
         dragger2.x = -6;
      }

      override public function set width(value:Number) : void
      {
         back.setActualSize(value,back.height);
         btn_close.x = value - btn_close.width - 3;
         text_inpput.setSize(value - 2 * text_inpput.x,30);
         enterArrow.x = value - 37;
         text_chat.setSize(value - 13,text_chat.height);
         dragger1.x = dragger3.x = value - 20;
         head_mc.scaleX = Math.max(1,(value - 5) / 650);
         head_mc.mask_mc.width = (value - 5) / head_mc.scaleX;
         invalidateSize();
      }

      override public function set height(value:Number) : void
      {
         value = Math.max(value,_minHeight);
         back.setActualSize(back.width,value);
         text_inpput.y = value - 40;
         enterArrow.y = value - 30;
         text_chat.setSize(text_chat.width,value - 95);
         dragger2.y = dragger3.y = value - 20;
         invalidateSize();
      }

      override protected function draw() : void
      {
         super.draw();
         btn_hide.x = (btn_close.visible ? btn_close.x : width) - btn_hide.width - 5;
         statusIndicator.x = btn_hide.x - 20;
         statusIndicator.y = 17;
         labelTextField.x = 10;
         labelTextField.width = statusIndicator.x - 14;
      }
   }
}
