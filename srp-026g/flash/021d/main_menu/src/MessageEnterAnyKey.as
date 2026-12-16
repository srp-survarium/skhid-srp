package
{
   import flash.display.Shape;
   import flash.text.TextField;
   import flash.text.TextFieldAutoSize;
   import flash.text.TextFormat;
   import survarium.messages.MessagePressKeybind;

   // Keep the action icon and the binding request wired to the active
   // control. Give the prompt the same metal frame as its conflict dialog.
   public dynamic class MessageEnterAnyKey extends MessagePressKeybind
   {
      public function MessageEnterAnyKey()
      {
         super();
         if(getChildAt(0) is Shape) removeChildAt(0);
      }

      override public function setMessageData(id:int, data:Object) : void
      {
         super.setMessageData(id,data);
         var plate:McMeesageBackground_01 = new McMeesageBackground_01();
         addChildAt(plate,0);
         plate.width = 318;
         caption(textFieldAction,data.textActionLabel,18,0xffd18a,24);
         Icon.y = textFieldAction.y + 3;
         caption(textField,data.textLabel,16,0xbccbcb,textFieldAction.y + textFieldAction.height + 8);
         plate.height = textField.y + textField.height + 24;
      }

      private function caption(field:TextField, value:String, size:int, colour:uint, top:Number) : void
      {
         field.defaultTextFormat = new TextFormat("Calibri",size,colour,true,null,null,null,null,"center");
         field.embedFonts = true;
         field.autoSize = TextFieldAutoSize.LEFT;
         field.wordWrap = field.multiline = true;
         field.x = 34;
         field.width = 250;
         field.y = top;
         field.text = value;
      }
   }
}
